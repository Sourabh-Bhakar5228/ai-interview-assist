use axum::{
    extract::{ws::WebSocketUpgrade, Path, Query, State},
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;

use crate::{
    errors::{AppError, AppResult},
    interview::websocket::{build_ice_servers, handle_ws_connection, IceConfigResponse},
    middleware::auth::AuthUser,
    schemas::interview::{
        EndInterviewRequest, InterviewHistoryQuery, MockInterviewResponse,
        PaginatedInterviewHistoryResponse, StartInterviewRequest, SubmitInterviewAnswerRequest,
    },
    state::AppState,
};

#[derive(Debug, Deserialize, Default)]
pub struct WsAuthQuery {
    pub token: Option<String>,
}

pub async fn start_interview(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(payload): Json<StartInterviewRequest>,
) -> AppResult<impl IntoResponse> {
    let res: MockInterviewResponse = state
        .interview_service
        .start_interview(&auth_user.user_id, payload)
        .await?;
    Ok((StatusCode::CREATED, Json(res)))
}

pub async fn submit_answer(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(payload): Json<SubmitInterviewAnswerRequest>,
) -> AppResult<Json<MockInterviewResponse>> {
    let res = state
        .interview_service
        .submit_answer(&auth_user.user_id, payload)
        .await?;
    Ok(Json(res))
}

pub async fn end_interview(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(payload): Json<EndInterviewRequest>,
) -> AppResult<Json<MockInterviewResponse>> {
    let res = state
        .interview_service
        .end_interview(&auth_user.user_id, payload)
        .await?;
    Ok(Json(res))
}

pub async fn get_interview(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<MockInterviewResponse>> {
    let res = state
        .interview_service
        .get_interview(&auth_user.user_id, &id)
        .await?;
    Ok(Json(res))
}

pub async fn get_history(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<InterviewHistoryQuery>,
) -> AppResult<Json<PaginatedInterviewHistoryResponse>> {
    let res = state
        .interview_service
        .get_history(&auth_user.user_id, query)
        .await?;
    Ok(Json(res))
}

pub async fn get_ice_config(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<IceConfigResponse>> {
    // Ensure session exists and belongs to the authenticated user
    let _ = state
        .interview_service
        .get_interview(&auth_user.user_id, &id)
        .await?;

    Ok(Json(IceConfigResponse {
        ice_servers: build_ice_servers(&state.settings),
    }))
}

pub async fn interview_ws(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<WsAuthQuery>,
    headers: HeaderMap,
) -> AppResult<impl IntoResponse> {
    let bearer = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|t| !t.is_empty());

    let raw_token = bearer
        .or_else(|| query.token.as_deref().map(str::trim).filter(|t| !t.is_empty()))
        .ok_or_else(|| AppError::Unauthorized("Missing WebSocket auth token".to_string()))?;

    let claims = state
        .auth_service
        .jwt_service()
        .verify_access_token(raw_token)?;

    let session = state
        .interview_service
        .get_interview(&claims.sub, &id)
        .await?;

    Ok(ws.on_upgrade(move |socket| {
        handle_ws_connection(socket, state, id, claims.sub, session)
    }))
}
