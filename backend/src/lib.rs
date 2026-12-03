pub mod ai;
pub mod analytics;
pub mod coding;
pub mod config;
pub mod database;
pub mod errors;
pub mod handlers;
pub mod interview;
pub mod middleware;
pub mod models;
pub mod repositories;
pub mod routes;
pub mod schemas;
pub mod services;
pub mod state;
pub mod utils;

use axum::Router;
use tower_http::trace::TraceLayer;

use crate::{middleware::cors::build_cors_layer, state::AppState};

/// Build the configured Axum `Router` with middleware and centralized `AppState`.
pub fn build_app(state: AppState) -> Router {
    let cors = build_cors_layer(&state.settings);

    routes::create_router(state.clone())
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}
