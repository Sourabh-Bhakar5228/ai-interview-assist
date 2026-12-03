use std::sync::Arc;

use chrono::{Duration, Utc};
use validator::Validate;

use crate::{
    config::Settings,
    errors::{AppError, AppResult},
    models::{ActionTokenPurpose, ActionTokenRecord, RefreshTokenRecord, User, UserRole},
    repositories::{TokenRepository, UserRepository},
    schemas::{
        auth::{
            AuthTokensResponse, ForgotPasswordRequest, LoginRequest, MessageResponse,
            RegisterRequest, ResetPasswordRequest, VerifyEmailRequest,
        },
        user::{UpdateProfileRequest, UserResponse},
    },
    services::{
        jwt_service::JwtService,
        password_service::{
            generate_opaque_token, hash_password, hash_token, verify_password,
        },
    },
};

#[derive(Clone)]
pub struct AuthService {
    users: Arc<dyn UserRepository>,
    tokens: Arc<dyn TokenRepository>,
    jwt: JwtService,
    settings: Arc<Settings>,
}

impl AuthService {
    pub fn new(
        users: Arc<dyn UserRepository>,
        tokens: Arc<dyn TokenRepository>,
        settings: Arc<Settings>,
    ) -> Self {
        let jwt = JwtService::new(&settings.jwt_secret, settings.jwt_access_expires_in_secs);
        Self {
            users,
            tokens,
            jwt,
            settings,
        }
    }

    pub fn jwt_service(&self) -> &JwtService {
        &self.jwt
    }

    pub async fn register(&self, req: RegisterRequest) -> AppResult<AuthTokensResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let email = req.email.trim().to_lowercase();
        if self.users.find_by_email(&email).await?.is_some() {
            return Err(AppError::Conflict(
                "An account with this email already exists".to_string(),
            ));
        }

        let password_hash = hash_password(&req.password)?;
        let now = Utc::now();

        let user = User {
            id: None,
            name: req.name.trim().to_string(),
            email,
            password_hash,
            role: UserRole::Candidate,
            is_verified: false,
            experience: req.experience.unwrap_or(0),
            target_role: req.target_role.map(|r| r.trim().to_string()),
            skills: req
                .skills
                .unwrap_or_default()
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            created_at: now,
            updated_at: now,
        };

        let created = self.users.create(user).await?;
        let user_id = created
            .id_hex()
            .ok_or_else(|| AppError::Internal("Created user missing ID".to_string()))?;

        // Issue email verification token (stored hashed)
        let verify_token = generate_opaque_token();
        self.tokens
            .store_action_token(ActionTokenRecord {
                id: None,
                user_id: user_id.clone(),
                token_hash: hash_token(&verify_token),
                purpose: ActionTokenPurpose::EmailVerification,
                expires_at: now + Duration::hours(24),
                used_at: None,
                created_at: now,
            })
            .await?;

        if !self.settings.is_production() {
            tracing::debug!(user_id = %user_id, verify_token = %verify_token, "Generated email verification token");
        }

        self.issue_tokens_for_user(created).await
    }

    pub async fn login(&self, req: LoginRequest) -> AppResult<AuthTokensResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let email = req.email.trim().to_lowercase();
        let user = self
            .users
            .find_by_email(&email)
            .await?
            .ok_or_else(|| AppError::Unauthorized("Invalid email or password".to_string()))?;

        let valid = verify_password(&req.password, &user.password_hash)?;
        if !valid {
            return Err(AppError::Unauthorized(
                "Invalid email or password".to_string(),
            ));
        }

        self.issue_tokens_for_user(user).await
    }

    pub async fn refresh(&self, raw_refresh_token: &str) -> AppResult<AuthTokensResponse> {
        if raw_refresh_token.trim().is_empty() {
            return Err(AppError::Unauthorized("Refresh token is required".to_string()));
        }

        let token_hash = hash_token(raw_refresh_token);
        let record = self
            .tokens
            .find_active_refresh_token(&token_hash)
            .await?
            .ok_or_else(|| AppError::Unauthorized("Invalid or expired refresh token".to_string()))?;

        // Rotate refresh token: revoke the old token immediately
        self.tokens.revoke_refresh_token(&token_hash).await?;

        let user = self
            .users
            .find_by_id(&record.user_id)
            .await?
            .ok_or_else(|| AppError::Unauthorized("User no longer exists".to_string()))?;

        self.issue_tokens_for_user(user).await
    }

    pub async fn logout(&self, raw_refresh_token: Option<&str>) -> AppResult<MessageResponse> {
        if let Some(token) = raw_refresh_token.filter(|t| !t.trim().is_empty()) {
            let token_hash = hash_token(token);
            self.tokens.revoke_refresh_token(&token_hash).await?;
        }

        Ok(MessageResponse {
            success: true,
            message: "Logged out successfully".to_string(),
            dev_token: None,
        })
    }

    pub async fn forgot_password(&self, req: ForgotPasswordRequest) -> AppResult<MessageResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let email = req.email.trim().to_lowercase();
        let mut dev_token = None;

        if let Some(user) = self.users.find_by_email(&email).await? {
            if let Some(user_id) = user.id_hex() {
                let raw_token = generate_opaque_token();
                let now = Utc::now();

                self.tokens
                    .store_action_token(ActionTokenRecord {
                        id: None,
                        user_id,
                        token_hash: hash_token(&raw_token),
                        purpose: ActionTokenPurpose::PasswordReset,
                        expires_at: now + Duration::minutes(30),
                        used_at: None,
                        created_at: now,
                    })
                    .await?;

                if !self.settings.is_production() {
                    dev_token = Some(raw_token);
                }
            }
        }

        Ok(MessageResponse {
            success: true,
            message: "If an account exists for that email, a password reset link has been sent."
                .to_string(),
            dev_token,
        })
    }

    pub async fn reset_password(&self, req: ResetPasswordRequest) -> AppResult<MessageResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let token_hash = hash_token(&req.token);
        let record = self
            .tokens
            .consume_action_token(&token_hash, ActionTokenPurpose::PasswordReset)
            .await?
            .ok_or_else(|| AppError::BadRequest("Invalid or expired reset token".to_string()))?;

        let new_hash = hash_password(&req.new_password)?;
        self.users.update_password(&record.user_id, &new_hash).await?;
        self.tokens
            .revoke_all_user_refresh_tokens(&record.user_id)
            .await?;

        Ok(MessageResponse {
            success: true,
            message: "Password has been reset successfully".to_string(),
            dev_token: None,
        })
    }

    pub async fn verify_email(&self, req: VerifyEmailRequest) -> AppResult<MessageResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let token_hash = hash_token(&req.token);
        let record = self
            .tokens
            .consume_action_token(&token_hash, ActionTokenPurpose::EmailVerification)
            .await?
            .ok_or_else(|| {
                AppError::BadRequest("Invalid or expired verification token".to_string())
            })?;

        self.users.mark_verified(&record.user_id).await?;

        Ok(MessageResponse {
            success: true,
            message: "Email verified successfully".to_string(),
            dev_token: None,
        })
    }

    pub async fn get_me(&self, user_id: &str) -> AppResult<UserResponse> {
        let user = self
            .users
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

        Ok(UserResponse::from(user))
    }

    pub async fn update_profile(
        &self,
        user_id: &str,
        req: UpdateProfileRequest,
    ) -> AppResult<UserResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let updated = self.users.update_profile(user_id, req).await?;
        Ok(UserResponse::from(updated))
    }

    async fn issue_tokens_for_user(&self, user: User) -> AppResult<AuthTokensResponse> {
        let user_id = user
            .id_hex()
            .ok_or_else(|| AppError::Internal("User missing ID".to_string()))?;

        let access_token = self
            .jwt
            .sign_access_token(&user_id, &user.email, user.role)?;

        let raw_refresh = generate_opaque_token();
        let now = Utc::now();
        let refresh_expires_at =
            now + Duration::seconds(self.settings.jwt_refresh_expires_in_secs as i64);

        self.tokens
            .store_refresh_token(RefreshTokenRecord {
                id: None,
                user_id,
                token_hash: hash_token(&raw_refresh),
                expires_at: refresh_expires_at,
                revoked_at: None,
                created_at: now,
            })
            .await?;

        Ok(AuthTokensResponse {
            access_token,
            refresh_token: raw_refresh,
            token_type: "Bearer",
            expires_in: self.jwt.access_ttl_secs(),
            user: UserResponse::from(user),
        })
    }
}
