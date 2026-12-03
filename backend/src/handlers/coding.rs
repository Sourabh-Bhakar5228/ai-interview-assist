use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};

use crate::{
    errors::AppResult,
    middleware::auth::AuthUser,
    models::CodeReviewFeedback,
    schemas::coding::{
        CodingProblemResponse, PaginatedProblemsResponse, PaginatedSubmissionsResponse,
        ProblemListQuery, ReviewCodeRequest, RunCodeRequest, RunCodeResponse,
        SubmissionListQuery, SubmissionResponse, SubmitCodeRequest,
    },
    state::AppState,
};

pub async fn list_problems(
    State(state): State<AppState>,
    Query(query): Query<ProblemListQuery>,
) -> AppResult<Json<PaginatedProblemsResponse>> {
    let res = state.coding_service.list_problems(query).await?;
    Ok(Json(res))
}

pub async fn get_problem(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Json<CodingProblemResponse>> {
    let res = state.coding_service.get_problem(&id).await?;
    Ok(Json(res))
}

pub async fn run_code(
    State(state): State<AppState>,
    _auth_user: AuthUser,
    Json(payload): Json<RunCodeRequest>,
) -> AppResult<Json<RunCodeResponse>> {
    let res = state.coding_service.run_code(payload).await?;
    Ok(Json(res))
}

pub async fn submit_code(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(payload): Json<SubmitCodeRequest>,
) -> AppResult<impl IntoResponse> {
    let res: SubmissionResponse = state
        .coding_service
        .submit_code(&auth_user.user_id, payload)
        .await?;
    Ok((StatusCode::CREATED, Json(res)))
}

pub async fn list_submissions(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<SubmissionListQuery>,
) -> AppResult<Json<PaginatedSubmissionsResponse>> {
    let res = state
        .coding_service
        .list_submissions(&auth_user.user_id, query)
        .await?;
    Ok(Json(res))
}

pub async fn review_code(
    State(state): State<AppState>,
    _auth_user: AuthUser,
    Json(payload): Json<ReviewCodeRequest>,
) -> AppResult<Json<CodeReviewFeedback>> {
    let res = state.coding_service.review_code(payload).await?;
    Ok(Json(res))
}
