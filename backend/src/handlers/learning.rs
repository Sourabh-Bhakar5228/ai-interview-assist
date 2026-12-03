use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};

use crate::{
    errors::AppResult,
    middleware::auth::AuthUser,
    schemas::learning::{
        CompleteLearningRequest, GenerateLearningPlanRequest, LearningPlanResponse,
        LearningProgressOverviewResponse, LearningRecommendationsResponse, WeeklyReportResponse,
    },
    state::AppState,
};

pub async fn generate_plan(
    State(state): State<AppState>,
    auth_user: AuthUser,
    payload: Option<Json<GenerateLearningPlanRequest>>,
) -> AppResult<impl IntoResponse> {
    let req = payload.map(|Json(p)| p).unwrap_or_default();
    let res: LearningPlanResponse = state
        .learning_service
        .generate_or_get_plan(&auth_user.user_id, req)
        .await?;

    let status = if res.reused_existing {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    Ok((status, Json(res)))
}

pub async fn get_recommendations(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<LearningRecommendationsResponse>> {
    let res = state
        .learning_service
        .get_recommendations(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}

pub async fn get_progress(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<LearningProgressOverviewResponse>> {
    let res = state
        .learning_service
        .get_progress(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}

pub async fn complete_learning(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(payload): Json<CompleteLearningRequest>,
) -> AppResult<Json<LearningProgressOverviewResponse>> {
    let res = state
        .learning_service
        .complete_learning(&auth_user.user_id, payload)
        .await?;
    Ok(Json(res))
}

pub async fn get_weekly_report(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<WeeklyReportResponse>> {
    let res = state
        .learning_service
        .get_weekly_report(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}
