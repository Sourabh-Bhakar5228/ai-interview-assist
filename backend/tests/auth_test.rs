use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use chrono::Utc;
use http_body_util::BodyExt;
use mongodb::bson::oid::ObjectId;
use serde_json::{json, Value};
use tokio::sync::Mutex;
use tower::ServiceExt;

use interviewiq_backend::{
    build_app,
    config::Settings,
    errors::{AppError, AppResult},
    models::{ActionTokenPurpose, ActionTokenRecord, RefreshTokenRecord, User, UserRole},
    repositories::{TokenRepository, UserRepository},
    schemas::user::UpdateProfileRequest,
    services::JwtService,
    state::AppState,
};

#[derive(Default)]
struct InMemoryUserRepo {
    users: Mutex<HashMap<String, User>>,
}

#[async_trait]
impl UserRepository for InMemoryUserRepo {
    async fn create(&self, mut user: User) -> AppResult<User> {
        let mut users = self.users.lock().await;
        if users.values().any(|u| u.email == user.email) {
            return Err(AppError::Conflict(
                "An account with this email already exists".to_string(),
            ));
        }
        let oid = ObjectId::new();
        user.id = Some(oid);
        users.insert(oid.to_hex(), user.clone());
        Ok(user)
    }

    async fn find_by_email(&self, email: &str) -> AppResult<Option<User>> {
        let users = self.users.lock().await;
        let normalized = email.to_lowercase();
        Ok(users.values().find(|u| u.email == normalized).cloned())
    }

    async fn find_by_id(&self, id: &str) -> AppResult<Option<User>> {
        let users = self.users.lock().await;
        Ok(users.get(id).cloned())
    }

    async fn update_profile(&self, id: &str, req: UpdateProfileRequest) -> AppResult<User> {
        let mut users = self.users.lock().await;
        let user = users
            .get_mut(id)
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

        if let Some(name) = req.name {
            user.name = name.trim().to_string();
        }
        if let Some(exp) = req.experience {
            user.experience = exp;
        }
        if let Some(target_role) = req.target_role {
            user.target_role = Some(target_role.trim().to_string());
        }
        if let Some(skills) = req.skills {
            user.skills = skills;
        }
        user.updated_at = Utc::now();
        Ok(user.clone())
    }

    async fn update_password(&self, id: &str, password_hash: &str) -> AppResult<()> {
        let mut users = self.users.lock().await;
        let user = users
            .get_mut(id)
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;
        user.password_hash = password_hash.to_string();
        user.updated_at = Utc::now();
        Ok(())
    }

    async fn mark_verified(&self, id: &str) -> AppResult<()> {
        let mut users = self.users.lock().await;
        let user = users
            .get_mut(id)
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;
        user.is_verified = true;
        user.updated_at = Utc::now();
        Ok(())
    }
}

#[derive(Default)]
struct InMemoryTokenRepo {
    refresh_tokens: Mutex<HashMap<String, RefreshTokenRecord>>,
    action_tokens: Mutex<HashMap<String, ActionTokenRecord>>,
}

#[async_trait]
impl TokenRepository for InMemoryTokenRepo {
    async fn store_refresh_token(&self, record: RefreshTokenRecord) -> AppResult<()> {
        let mut map = self.refresh_tokens.lock().await;
        map.insert(record.token_hash.clone(), record);
        Ok(())
    }

    async fn find_active_refresh_token(
        &self,
        token_hash: &str,
    ) -> AppResult<Option<RefreshTokenRecord>> {
        let map = self.refresh_tokens.lock().await;
        Ok(map
            .get(token_hash)
            .filter(|r| r.revoked_at.is_none() && r.expires_at > Utc::now())
            .cloned())
    }

    async fn revoke_refresh_token(&self, token_hash: &str) -> AppResult<()> {
        let mut map = self.refresh_tokens.lock().await;
        if let Some(r) = map.get_mut(token_hash) {
            r.revoked_at = Some(Utc::now());
        }
        Ok(())
    }

    async fn revoke_all_user_refresh_tokens(&self, user_id: &str) -> AppResult<()> {
        let mut map = self.refresh_tokens.lock().await;
        for r in map.values_mut() {
            if r.user_id == user_id && r.revoked_at.is_none() {
                r.revoked_at = Some(Utc::now());
            }
        }
        Ok(())
    }

    async fn store_action_token(&self, record: ActionTokenRecord) -> AppResult<()> {
        let mut map = self.action_tokens.lock().await;
        map.insert(record.token_hash.clone(), record);
        Ok(())
    }

    async fn consume_action_token(
        &self,
        token_hash: &str,
        purpose: ActionTokenPurpose,
    ) -> AppResult<Option<ActionTokenRecord>> {
        let mut map = self.action_tokens.lock().await;
        if let Some(record) = map.get_mut(token_hash) {
            if record.purpose == purpose
                && record.used_at.is_none()
                && record.expires_at > Utc::now()
            {
                record.used_at = Some(Utc::now());
                return Ok(Some(record.clone()));
            }
        }
        Ok(None)
    }
}

fn test_settings(rate_limit: u64) -> Settings {
    Settings {
        app_name: "InterviewIQ-Test".to_string(),
        app_env: "development".to_string(),
        host: "127.0.0.1".to_string(),
        port: 0,
        cors_allowed_origins: vec!["http://localhost:3000".to_string()],
        mongodb_uri: "mongodb://localhost:27017".to_string(),
        mongodb_db_name: "interviewiq_test".to_string(),
        redis_url: "redis://localhost:6379".to_string(),
        gemini_api_key: String::new(),
        gemini_model: "gemini-2.0-flash".to_string(),
        jwt_secret: "test_secret_key_for_interviewiq_auth_tests".to_string(),
        jwt_access_expires_in_secs: 900,
        jwt_refresh_expires_in_secs: 604800,
        auth_rate_limit_max_requests: rate_limit,
        auth_rate_limit_window_secs: 60,
        webrtc_stun_urls: vec!["stun:stun.l.google.com:19302".to_string()],
        webrtc_turn_url: None,
        webrtc_turn_username: None,
        webrtc_turn_credential: None,
    }
}

fn test_app(rate_limit: u64) -> (axum::Router, AppState) {
    let users = Arc::new(InMemoryUserRepo::default());
    let tokens = Arc::new(InMemoryTokenRepo::default());
    let state = AppState::for_tests(test_settings(rate_limit), users, tokens);
    let app = build_app(state.clone());
    (app, state)
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn test_register_login_and_protected_routes() {
    let (app, _) = test_app(100);

    // 1. Register
    let register_req = Request::builder()
        .method("POST")
        .uri("/api/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Alice Dev",
                "email": "alice@example.com",
                "password": "StrongPassword123!",
                "experience": 4,
                "target_role": "Senior Rust Engineer",
                "skills": ["Rust", "Axum", "MongoDB"]
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(register_req).await.unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    assert!(res.headers().get(header::SET_COOKIE).is_some());

    let reg_json = json_body(res).await;
    assert!(reg_json["access_token"].is_string());
    assert!(reg_json["refresh_token"].is_string());
    assert!(reg_json["user"].get("password_hash").is_none());
    assert_eq!(reg_json["user"]["email"], "alice@example.com");

    // 2. Duplicate registration fails with 409 Conflict
    let dup_req = Request::builder()
        .method("POST")
        .uri("/api/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Alice Dev",
                "email": "alice@example.com",
                "password": "StrongPassword123!"
            })
            .to_string(),
        ))
        .unwrap();
    let dup_res = app.clone().oneshot(dup_req).await.unwrap();
    assert_eq!(dup_res.status(), StatusCode::CONFLICT);

    // 3. Login with valid credentials
    let login_req = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "email": "alice@example.com",
                "password": "StrongPassword123!"
            })
            .to_string(),
        ))
        .unwrap();
    let login_res = app.clone().oneshot(login_req).await.unwrap();
    assert_eq!(login_res.status(), StatusCode::OK);
    let login_json = json_body(login_res).await;
    let access_token = login_json["access_token"].as_str().unwrap().to_string();

    // 4. Protected route without token -> 401
    let unauth_me = Request::builder()
        .method("GET")
        .uri("/api/auth/me")
        .body(Body::empty())
        .unwrap();
    let unauth_res = app.clone().oneshot(unauth_me).await.unwrap();
    assert_eq!(unauth_res.status(), StatusCode::UNAUTHORIZED);

    // 5. Protected route with valid token -> 200
    let auth_me = Request::builder()
        .method("GET")
        .uri("/api/auth/me")
        .header(header::AUTHORIZATION, format!("Bearer {access_token}"))
        .body(Body::empty())
        .unwrap();
    let me_res = app.clone().oneshot(auth_me).await.unwrap();
    assert_eq!(me_res.status(), StatusCode::OK);
    let me_json = json_body(me_res).await;
    assert_eq!(me_json["name"], "Alice Dev");

    // 6. Update profile -> 200
    let update_req = Request::builder()
        .method("PATCH")
        .uri("/api/users/profile")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {access_token}"))
        .body(Body::from(
            json!({
                "experience": 5,
                "target_role": "Staff Rust Architect",
                "skills": ["Rust", "Tokio", "Distributed Systems"]
            })
            .to_string(),
        ))
        .unwrap();
    let update_res = app.clone().oneshot(update_req).await.unwrap();
    assert_eq!(update_res.status(), StatusCode::OK);
    let updated_json = json_body(update_res).await;
    assert_eq!(updated_json["experience"], 5);
    assert_eq!(updated_json["target_role"], "Staff Rust Architect");
}

#[tokio::test]
async fn test_invalid_credentials() {
    let (app, _) = test_app(100);

    let register_req = Request::builder()
        .method("POST")
        .uri("/api/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Bob",
                "email": "bob@example.com",
                "password": "CorrectPassword123!"
            })
            .to_string(),
        ))
        .unwrap();
    let _ = app.clone().oneshot(register_req).await.unwrap();

    // Wrong password
    let bad_login = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "email": "bob@example.com",
                "password": "WrongPassword!"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.oneshot(bad_login).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_expired_token_rejected_on_protected_route() {
    let (app, state) = test_app(100);
    let expired_jwt = JwtService::new(&state.settings.jwt_secret, 0);
    let token = expired_jwt
        .sign_access_token("user123", "exp@example.com", UserRole::Candidate)
        .unwrap();

    // Wait 1.1 seconds so exp <= now
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;

    let req = Request::builder()
        .method("GET")
        .uri("/api/auth/me")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_role_based_authorization() {
    let (app, state) = test_app(100);
    let jwt = state.auth_service.jwt_service();

    let candidate_token = jwt
        .sign_access_token("cand-1", "cand@example.com", UserRole::Candidate)
        .unwrap();
    let admin_token = jwt
        .sign_access_token("admin-1", "admin@example.com", UserRole::Admin)
        .unwrap();

    // Candidate cannot access admin route -> 403 Forbidden
    let cand_req = Request::builder()
        .method("GET")
        .uri("/api/users/admin/ping")
        .header(header::AUTHORIZATION, format!("Bearer {candidate_token}"))
        .body(Body::empty())
        .unwrap();
    let cand_res = app.clone().oneshot(cand_req).await.unwrap();
    assert_eq!(cand_res.status(), StatusCode::FORBIDDEN);

    // Admin can access admin route -> 200 OK
    let admin_req = Request::builder()
        .method("GET")
        .uri("/api/users/admin/ping")
        .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
        .body(Body::empty())
        .unwrap();
    let admin_res = app.oneshot(admin_req).await.unwrap();
    assert_eq!(admin_res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_refresh_rotation_logout_and_password_reset() {
    let (app, _) = test_app(100);

    let register_req = Request::builder()
        .method("POST")
        .uri("/api/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Carol",
                "email": "carol@example.com",
                "password": "InitialPassword123!"
            })
            .to_string(),
        ))
        .unwrap();
    let reg_res = app.clone().oneshot(register_req).await.unwrap();
    let reg_json = json_body(reg_res).await;
    let refresh_1 = reg_json["refresh_token"].as_str().unwrap().to_string();

    // Refresh rotates token
    let refresh_req = Request::builder()
        .method("POST")
        .uri("/api/auth/refresh")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "refresh_token": refresh_1 }).to_string()))
        .unwrap();
    let refresh_res = app.clone().oneshot(refresh_req).await.unwrap();
    assert_eq!(refresh_res.status(), StatusCode::OK);
    let refresh_json = json_body(refresh_res).await;
    let refresh_2 = refresh_json["refresh_token"].as_str().unwrap().to_string();
    assert_ne!(refresh_1, refresh_2);

    // Reusing rotated token fails
    let reuse_req = Request::builder()
        .method("POST")
        .uri("/api/auth/refresh")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "refresh_token": refresh_1 }).to_string()))
        .unwrap();
    let reuse_res = app.clone().oneshot(reuse_req).await.unwrap();
    assert_eq!(reuse_res.status(), StatusCode::UNAUTHORIZED);

    // Logout revokes refresh_2
    let logout_req = Request::builder()
        .method("POST")
        .uri("/api/auth/logout")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "refresh_token": refresh_2 }).to_string()))
        .unwrap();
    let logout_res = app.clone().oneshot(logout_req).await.unwrap();
    assert_eq!(logout_res.status(), StatusCode::OK);

    let after_logout_req = Request::builder()
        .method("POST")
        .uri("/api/auth/refresh")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "refresh_token": refresh_2 }).to_string()))
        .unwrap();
    let after_logout_res = app.clone().oneshot(after_logout_req).await.unwrap();
    assert_eq!(after_logout_res.status(), StatusCode::UNAUTHORIZED);

    // Forgot & reset password
    let forgot_req = Request::builder()
        .method("POST")
        .uri("/api/auth/forgot-password")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "email": "carol@example.com" }).to_string()))
        .unwrap();
    let forgot_res = app.clone().oneshot(forgot_req).await.unwrap();
    assert_eq!(forgot_res.status(), StatusCode::OK);
    let forgot_json = json_body(forgot_res).await;
    let reset_token = forgot_json["dev_token"].as_str().unwrap().to_string();

    let reset_req = Request::builder()
        .method("POST")
        .uri("/api/auth/reset-password")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "token": reset_token,
                "new_password": "NewSecurePassword456!"
            })
            .to_string(),
        ))
        .unwrap();
    let reset_res = app.clone().oneshot(reset_req).await.unwrap();
    assert_eq!(reset_res.status(), StatusCode::OK);

    // Login with new password succeeds
    let login_new = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "email": "carol@example.com",
                "password": "NewSecurePassword456!"
            })
            .to_string(),
        ))
        .unwrap();
    let login_new_res = app.oneshot(login_new).await.unwrap();
    assert_eq!(login_new_res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_auth_rate_limiting() {
    let (app, _) = test_app(2);

    for i in 0..3 {
        let req = Request::builder()
            .method("POST")
            .uri("/api/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                json!({
                    "email": "nobody@example.com",
                    "password": "pass"
                })
                .to_string(),
            ))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        if i < 2 {
            assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        } else {
            assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
        }
    }
}
