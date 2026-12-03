use axum::{
    extract::{Multipart, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;

use crate::{
    errors::{AppError, AppResult},
    middleware::auth::{AuthUser, OptionalAuthUser},
    schemas::ats::{
        AnalyzeGeneralAtsRequest, AnalyzeJobSpecificAtsRequest, AtsReportResponse,
        AtsResumeUploadResponse, ClaimResumeRequest, ClaimResumeResponse, ParseResumeRequest,
        ResumeHistoryItem,
    },
    state::AppState,
    utils::resume_parser::MAX_RESUME_BYTES,
};

#[derive(Debug, Deserialize, Default)]
pub struct SessionTokenQuery {
    pub session_token: Option<String>,
}

fn extract_session_token<'a>(headers: &'a HeaderMap, query: &'a SessionTokenQuery) -> Option<&'a str> {
    headers
        .get("x-session-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            query
                .session_token
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
}

pub async fn upload_resume_public(
    State(state): State<AppState>,
    OptionalAuthUser(auth_user): OptionalAuthUser,
    mut multipart: Multipart,
) -> AppResult<impl IntoResponse> {
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Invalid multipart payload: {e}")))?
    {
        if field.name() == Some("file") || field.file_name().is_some() {
            let filename = field
                .file_name()
                .map(ToOwned::to_owned)
                .ok_or_else(|| AppError::BadRequest("Missing filename in upload".to_string()))?;

            let bytes = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("Failed to read uploaded file: {e}")))?;

            if bytes.len() > MAX_RESUME_BYTES {
                return Err(AppError::BadRequest(
                    "Resume file exceeds 5 MB limit".to_string(),
                ));
            }

            let viewer_id = auth_user.as_ref().map(|u| u.user_id.as_str());
            let res: AtsResumeUploadResponse = state
                .ats_service
                .upload_resume(viewer_id, &filename, &bytes)
                .await?;
            return Ok((StatusCode::CREATED, Json(res)));
        }
    }

    Err(AppError::BadRequest(
        "Multipart form must contain a 'file' field".to_string(),
    ))
}

pub async fn parse_resume(
    State(state): State<AppState>,
    OptionalAuthUser(auth_user): OptionalAuthUser,
    headers: HeaderMap,
    Query(query): Query<SessionTokenQuery>,
    Json(payload): Json<ParseResumeRequest>,
) -> AppResult<Json<AtsResumeUploadResponse>> {
    let viewer_id = auth_user.as_ref().map(|u| u.user_id.as_str());
    let sess = extract_session_token(&headers, &query);
    let res = state
        .ats_service
        .parse_resume(viewer_id, sess, payload)
        .await?;
    Ok(Json(res))
}

pub async fn analyze_general(
    State(state): State<AppState>,
    OptionalAuthUser(auth_user): OptionalAuthUser,
    headers: HeaderMap,
    Query(query): Query<SessionTokenQuery>,
    Json(payload): Json<AnalyzeGeneralAtsRequest>,
) -> AppResult<Json<AtsReportResponse>> {
    let viewer_id = auth_user.as_ref().map(|u| u.user_id.as_str());
    let sess = extract_session_token(&headers, &query);
    let res = state
        .ats_service
        .analyze_general(viewer_id, sess, payload)
        .await?;
    Ok(Json(res))
}

pub async fn analyze_job_specific(
    State(state): State<AppState>,
    OptionalAuthUser(auth_user): OptionalAuthUser,
    headers: HeaderMap,
    Query(query): Query<SessionTokenQuery>,
    Json(payload): Json<AnalyzeJobSpecificAtsRequest>,
) -> AppResult<Json<AtsReportResponse>> {
    let viewer_id = auth_user.as_ref().map(|u| u.user_id.as_str());
    let sess = extract_session_token(&headers, &query);
    let res = state
        .ats_service
        .analyze_job_specific(viewer_id, sess, payload)
        .await?;
    Ok(Json(res))
}

pub async fn get_ats_report(
    State(state): State<AppState>,
    OptionalAuthUser(auth_user): OptionalAuthUser,
    headers: HeaderMap,
    Query(query): Query<SessionTokenQuery>,
    Path(id): Path<String>,
) -> AppResult<Json<AtsReportResponse>> {
    let viewer_id = auth_user.as_ref().map(|u| u.user_id.as_str());
    let sess = extract_session_token(&headers, &query);
    let res = state.ats_service.get_report(&id, viewer_id, sess).await?;
    Ok(Json(res))
}

pub async fn claim_resume(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(payload): Json<ClaimResumeRequest>,
) -> AppResult<Json<ClaimResumeResponse>> {
    let res = state
        .ats_service
        .claim_resume(&auth_user.user_id, payload)
        .await?;
    Ok(Json(res))
}

pub async fn get_resume_history(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<Vec<ResumeHistoryItem>>> {
    let res = state
        .ats_service
        .get_resume_history(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}
