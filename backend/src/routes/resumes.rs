use axum::{
    extract::DefaultBodyLimit,
    middleware,
    routing::{get, post},
    Router,
};

use crate::{
    handlers::resumes,
    middleware::{auth::require_auth, rate_limit::rate_limit_auth},
    state::AppState,
    utils::resume_parser::MAX_RESUME_BYTES,
};

pub fn resume_router(state: AppState) -> Router<AppState> {
    let upload_route = Router::new()
        .route("/upload", post(resumes::upload_resume))
        .layer(DefaultBodyLimit::max(MAX_RESUME_BYTES + 64 * 1024));

    let ai_routes = Router::new()
        .route("/analyze", post(resumes::analyze_resume))
        .route("/generate-questions", post(resumes::generate_questions))
        .route_layer(middleware::from_fn_with_state(state.clone(), rate_limit_auth));

    Router::new()
        .merge(upload_route)
        .merge(ai_routes)
        .route("/report", get(resumes::get_report))
        .route_layer(middleware::from_fn_with_state(state, require_auth))
}

pub fn jd_router(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/analyze", post(resumes::analyze_jd))
        .route_layer(middleware::from_fn_with_state(state.clone(), rate_limit_auth))
        .route_layer(middleware::from_fn_with_state(state, require_auth))
}
