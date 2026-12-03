use axum::{
    extract::DefaultBodyLimit,
    middleware,
    routing::{get, post},
    Router,
};

use crate::{
    handlers::ats,
    middleware::{auth::require_auth, rate_limit::rate_limit_auth},
    state::AppState,
    utils::resume_parser::MAX_RESUME_BYTES,
};

pub fn ats_router(state: AppState) -> Router<AppState> {
    let analyze = Router::new()
        .route("/analyze/general", post(ats::analyze_general))
        .route("/analyze/job-specific", post(ats::analyze_job_specific))
        .route_layer(middleware::from_fn_with_state(state, rate_limit_auth));

    Router::new()
        .merge(analyze)
        .route("/report/{id}", get(ats::get_ats_report))
}

pub fn resumes_public_and_protected_router(state: AppState) -> Router<AppState> {
    let upload = Router::new()
        .route("/upload", post(ats::upload_resume_public))
        .layer(DefaultBodyLimit::max(MAX_RESUME_BYTES + 64 * 1024));

    let protected = Router::new()
        .route("/claim", post(ats::claim_resume))
        .route("/history", get(ats::get_resume_history))
        .route_layer(middleware::from_fn_with_state(state, require_auth));

    Router::new()
        .merge(upload)
        .route("/parse", post(ats::parse_resume))
        .merge(protected)
}
