pub mod answers;
pub mod analytics;
pub mod auth;
pub mod coding;
pub mod health;
pub mod interviews;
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
        .nest("/users", users::router(state))
        .nest("/questions", questions::router())
        .nest("/answers", answers::router())
        .nest("/coding", coding::router())
        .nest("/interviews", interviews::router())
        .nest("/resumes", resumes::router())
        .nest("/analytics", analytics::router());

    Router::new()
        .merge(health::router())
        .nest("/api", api_routes.clone())
        .nest("/api/v1", api_routes)
}
