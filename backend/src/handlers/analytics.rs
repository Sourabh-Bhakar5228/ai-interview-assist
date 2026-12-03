use axum::{extract::State, Json};

use crate::{
    errors::AppResult,
    middleware::auth::AuthUser,
    schemas::analytics::{
        AnalyticsRecommendationsResponse, DashboardAnalyticsResponse, PerformanceAnalyticsResponse,
        SkillsAnalyticsResponse, WeeklyAnalyticsResponse,
    },
    state::AppState,
};

pub async fn get_dashboard(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<DashboardAnalyticsResponse>> {
    let res = state
        .analytics_service
        .get_dashboard(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}

pub async fn get_performance(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<PerformanceAnalyticsResponse>> {
    let res = state
        .analytics_service
        .get_performance(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}

pub async fn get_skills(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<SkillsAnalyticsResponse>> {
    let res = state
        .analytics_service
        .get_skills(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}

pub async fn get_weekly(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<WeeklyAnalyticsResponse>> {
    let res = state
        .analytics_service
        .get_weekly(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}

pub async fn get_recommendations(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<AnalyticsRecommendationsResponse>> {
    let res = state
        .analytics_service
        .get_recommendations(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}
