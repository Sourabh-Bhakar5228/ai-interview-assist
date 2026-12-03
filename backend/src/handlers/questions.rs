use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};

use crate::{
    errors::AppResult,
    middleware::auth::{AuthUser, OptionalAuthUser},
    models::{TopicCategory, QUESTION_CATEGORIES},
    schemas::question::{
        CreateQuestionRequest, GenerateQuestionRequest, LearningProgressResponse,
        PaginatedQuestionsResponse, QuestionListQuery, QuestionResponse, ToggleProgressResponse,
    },
    state::AppState,
};

pub async fn list_categories() -> Json<&'static [TopicCategory]> {
    Json(QUESTION_CATEGORIES)
}

pub async fn list_questions(
    State(state): State<AppState>,
    OptionalAuthUser(auth_user): OptionalAuthUser,
    Query(query): Query<QuestionListQuery>,
) -> AppResult<Json<PaginatedQuestionsResponse>> {
    let viewer_id = auth_user.as_ref().map(|u| u.user_id.as_str());
    let res = state
        .question_service
        .list_questions(query, viewer_id)
        .await?;
    Ok(Json(res))
}

pub async fn get_question(
    State(state): State<AppState>,
    OptionalAuthUser(auth_user): OptionalAuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<QuestionResponse>> {
    let viewer_id = auth_user.as_ref().map(|u| u.user_id.as_str());
    let res = state
        .question_service
        .get_question_by_id(&id, viewer_id)
        .await?;
    Ok(Json(res))
}

pub async fn list_by_topic(
    State(state): State<AppState>,
    OptionalAuthUser(auth_user): OptionalAuthUser,
    Path(topic): Path<String>,
    Query(query): Query<QuestionListQuery>,
) -> AppResult<Json<PaginatedQuestionsResponse>> {
    let viewer_id = auth_user.as_ref().map(|u| u.user_id.as_str());
    let res = state
        .question_service
        .list_by_topic(&topic, query, viewer_id)
        .await?;
    Ok(Json(res))
}

pub async fn create_question(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(payload): Json<CreateQuestionRequest>,
) -> AppResult<impl IntoResponse> {
    let created = state
        .question_service
        .create_question(&auth_user.user_id, payload)
        .await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn generate_question(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(payload): Json<GenerateQuestionRequest>,
) -> AppResult<impl IntoResponse> {
    let generated = state
        .question_service
        .generate_question(&auth_user.user_id, payload)
        .await?;
    Ok((StatusCode::CREATED, Json(generated)))
}

pub async fn toggle_bookmark(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<ToggleProgressResponse>> {
    let res = state
        .question_service
        .toggle_bookmark(&auth_user.user_id, &id)
        .await?;
    Ok(Json(res))
}

pub async fn toggle_completed(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<ToggleProgressResponse>> {
    let res = state
        .question_service
        .toggle_completed(&auth_user.user_id, &id)
        .await?;
    Ok(Json(res))
}

pub async fn get_learning_progress(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<LearningProgressResponse>> {
    let res = state
        .question_service
        .get_learning_progress(&auth_user.user_id)
        .await?;
    Ok(Json(res))
}
