use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};

use crate::{
    errors::AppResult,
    middleware::auth::AuthUser,
    schemas::{
        auth::{
            ForgotPasswordRequest, LoginRequest, LogoutRequest, RefreshRequest, RegisterRequest,
            ResetPasswordRequest, VerifyEmailRequest,
        },
        user::UserResponse,
    },
    state::AppState,
};

const REFRESH_COOKIE_NAME: &str = "refresh_token";

fn build_refresh_cookie(token: String, max_age_secs: i64, is_prod: bool) -> Cookie<'static> {
    Cookie::build((REFRESH_COOKIE_NAME, token))
        .http_only(true)
        .secure(is_prod)
        .same_site(SameSite::Lax)
        .path("/api/auth")
        .max_age(axum_extra::extract::cookie::time::Duration::seconds(
            max_age_secs,
        ))
        .build()
}

fn clear_refresh_cookie(is_prod: bool) -> Cookie<'static> {
    Cookie::build((REFRESH_COOKIE_NAME, ""))
        .http_only(true)
        .secure(is_prod)
        .same_site(SameSite::Lax)
        .path("/api/auth")
        .max_age(axum_extra::extract::cookie::time::Duration::ZERO)
        .build()
}

pub async fn register(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(payload): Json<RegisterRequest>,
) -> AppResult<impl IntoResponse> {
    let tokens = state.auth_service.register(payload).await?;
    let cookie = build_refresh_cookie(
        tokens.refresh_token.clone(),
        state.settings.jwt_refresh_expires_in_secs as i64,
        state.settings.is_production(),
    );

    Ok((StatusCode::CREATED, jar.add(cookie), Json(tokens)))
}

pub async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(payload): Json<LoginRequest>,
) -> AppResult<impl IntoResponse> {
    let tokens = state.auth_service.login(payload).await?;
    let cookie = build_refresh_cookie(
        tokens.refresh_token.clone(),
        state.settings.jwt_refresh_expires_in_secs as i64,
        state.settings.is_production(),
    );

    Ok((StatusCode::OK, jar.add(cookie), Json(tokens)))
}

pub async fn refresh(
    State(state): State<AppState>,
    jar: CookieJar,
    payload: Option<Json<RefreshRequest>>,
) -> AppResult<impl IntoResponse> {
    let token_from_cookie = jar.get(REFRESH_COOKIE_NAME).map(|c| c.value().to_string());
    let token_from_body = payload.and_then(|Json(body)| body.refresh_token);
    let raw_token = token_from_cookie.or(token_from_body).unwrap_or_default();

    let tokens = state.auth_service.refresh(&raw_token).await?;
    let cookie = build_refresh_cookie(
        tokens.refresh_token.clone(),
        state.settings.jwt_refresh_expires_in_secs as i64,
        state.settings.is_production(),
    );

    Ok((StatusCode::OK, jar.add(cookie), Json(tokens)))
}

pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
    payload: Option<Json<LogoutRequest>>,
) -> AppResult<impl IntoResponse> {
    let token_from_cookie = jar.get(REFRESH_COOKIE_NAME).map(|c| c.value().to_string());
    let token_from_body = payload.and_then(|Json(body)| body.refresh_token);
    let raw_token = token_from_cookie.or(token_from_body);

    let res = state.auth_service.logout(raw_token.as_deref()).await?;
    let cleared = clear_refresh_cookie(state.settings.is_production());

    Ok((StatusCode::OK, jar.add(cleared), Json(res)))
}

pub async fn forgot_password(
    State(state): State<AppState>,
    Json(payload): Json<ForgotPasswordRequest>,
) -> AppResult<impl IntoResponse> {
    let res = state.auth_service.forgot_password(payload).await?;
    Ok((StatusCode::OK, Json(res)))
}

pub async fn reset_password(
    State(state): State<AppState>,
    Json(payload): Json<ResetPasswordRequest>,
) -> AppResult<impl IntoResponse> {
    let res = state.auth_service.reset_password(payload).await?;
    Ok((StatusCode::OK, Json(res)))
}

pub async fn verify_email(
    State(state): State<AppState>,
    Json(payload): Json<VerifyEmailRequest>,
) -> AppResult<impl IntoResponse> {
    let res = state.auth_service.verify_email(payload).await?;
    Ok((StatusCode::OK, Json(res)))
}

pub async fn me(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<UserResponse>> {
    let user = state.auth_service.get_me(&auth_user.user_id).await?;
    Ok(Json(user))
}
