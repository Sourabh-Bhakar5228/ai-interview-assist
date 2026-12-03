use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};

use crate::{
    errors::AppResult,
    middleware::auth::AuthUser,
    schemas::answer::{
        AnswerEvaluationResponse, AnswerHistoryQuery, EvaluateAnswerRequest, ImprovementResponse,
        PaginatedAnswerHistoryResponse, WeaknessesResponse,
    },
    state::AppState,
};

pub async fn evaluate_answer(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(payload): Json<EvaluateAnswerRequest>,
) -> AppResult<impl IntoResponse> {
    let evaluated = state
        .answer_service
        .evaluate_answer(&auth_user.user_id, payload)
        .await?;
    Ok((StatusCode::CREATED, Json(evaluated)))
}

pub async fn get_history(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<AnswerHistoryQuery>,
) -> AppResult<Json<PaginatedAnswerHistoryResponse>> {
    let res = state
        .answer_service
        .get_history(&auth_user.user_id, query)
        .await?;
    Ok(Json(res))
}

pub async fn get_evaluation_by_id(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<AnswerEvaluationResponse>> {
    let res = state
        .answer_service
        .get_by_id(&auth_user.user_id, &id)
        .await?;
    Ok(Json(res))
}

pub async fn get_weaknesses(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<WeaknessesResponse>> {
    let res = state
        .answer_service
        .get_weaknesses(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}

pub async fn get_improvement(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<ImprovementResponse>> {
    let res = state
        .answer_service
        .get_improvement(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}
