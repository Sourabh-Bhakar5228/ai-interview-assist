pub mod answers;
pub mod analytics;
pub mod ats;
pub mod auth;
pub mod coding;
pub mod health;
pub mod interviews;
pub mod learning;
pub mod questions;
pub mod resumes;
pub mod users;

use axum::Router;

use crate::state::AppState;

/// Assemble the top-level application router.
pub fn create_router(state: AppState) -> Router<AppState> {
    let api_routes = Router::new()
        .merge(health::router())
        .nest("/auth", auth::router(state.clone()))
        .nest("/users", users::router(state.clone()))
        .nest("/questions", questions::router(state.clone()))
        .nest("/answers", answers::router(state.clone()))
        .nest("/learning", learning::router(state.clone()))
        .nest("/coding", coding::router(state.clone()))
        .nest("/mock-interview", interviews::router(state.clone()))
        .nest("/interviews", interviews::router(state.clone()))
        .nest("/resume", resumes::resume_router(state.clone()))
        .nest("/resumes", ats::resumes_public_and_protected_router(state.clone()))
        .nest("/ats", ats::ats_router(state.clone()))
        .nest("/jd", resumes::jd_router(state.clone()))
        .nest("/analytics", analytics::router(state));

    Router::new()
        .merge(health::router())
        .nest("/api", api_routes.clone())
        .nest("/api/v1", api_routes)
}
