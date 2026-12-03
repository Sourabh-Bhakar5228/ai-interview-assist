use axum::{
    extract::{Multipart, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};

use crate::{
    errors::{AppError, AppResult},
    middleware::auth::AuthUser,
    schemas::resume::{
        AnalyzeJdRequest, AnalyzeResumeRequest, GenerateResumeQuestionsRequest,
        GeneratedResumeQuestionsResponse, JdAnalysisResponse, ResumeReportResponse,
        ResumeUploadResponse,
    },
    state::AppState,
    utils::resume_parser::MAX_RESUME_BYTES,
};

pub async fn upload_resume(
    State(state): State<AppState>,
    auth_user: AuthUser,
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

            let res: ResumeUploadResponse = state
                .resume_service
                .upload_resume(&auth_user.user_id, &filename, &bytes)
                .await?;
            return Ok((StatusCode::CREATED, Json(res)));
        }
    }

    Err(AppError::BadRequest(
        "Multipart form must contain a 'file' field".to_string(),
    ))
}

pub async fn analyze_resume(
    State(state): State<AppState>,
    auth_user: AuthUser,
    payload: Option<Json<AnalyzeResumeRequest>>,
) -> AppResult<Json<ResumeReportResponse>> {
    let req = payload.map(|Json(p)| p).unwrap_or_default();
    let res = state
        .resume_service
        .analyze_resume(&auth_user.user_id, req)
        .await?;
    Ok(Json(res))
}

pub async fn analyze_jd(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(payload): Json<AnalyzeJdRequest>,
) -> AppResult<impl IntoResponse> {
    let res: JdAnalysisResponse = state
        .resume_service
        .analyze_jd(&auth_user.user_id, payload)
        .await?;
    Ok((StatusCode::CREATED, Json(res)))
}

pub async fn get_report(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<ResumeReportResponse>> {
    let res = state
        .resume_service
        .get_latest_report(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}

pub async fn generate_questions(
    State(state): State<AppState>,
    auth_user: AuthUser,
    payload: Option<Json<GenerateResumeQuestionsRequest>>,
) -> AppResult<Json<GeneratedResumeQuestionsResponse>> {
    let req = payload.map(|Json(p)| p).unwrap_or_default();
    let res = state
        .resume_service
        .generate_questions(&auth_user.user_id, req)
        .await?;
    Ok(Json(res))
}
