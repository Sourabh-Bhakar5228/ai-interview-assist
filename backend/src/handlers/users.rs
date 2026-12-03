use axum::{extract::State, Json};
use serde_json::{json, Value};

use crate::{
    errors::AppResult,
    middleware::auth::{AuthUser, RequireAdmin},
    schemas::{
        ats::CandidateProfileResponse,
        user::{UpdateProfileRequest, UserResponse},
    },
    state::AppState,
};

pub async fn get_profile(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<CandidateProfileResponse>> {
    let profile = state
        .ats_service
        .get_candidate_profile(&auth_user.user_id)
        .await?;
    Ok(Json(profile))
}

pub async fn update_profile(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(payload): Json<UpdateProfileRequest>,
) -> AppResult<Json<UserResponse>> {
    let updated = state
        .auth_service
        .update_profile(&auth_user.user_id, payload)
        .await?;
    Ok(Json(updated))
}

pub async fn admin_ping(RequireAdmin(admin): RequireAdmin) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "admin_id": admin.user_id,
        "role": admin.role
    }))
}
