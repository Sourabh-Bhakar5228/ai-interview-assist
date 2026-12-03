use axum::{routing::get, Router};

use crate::{handlers::health, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health::health_check))
        .route("/health/ready", get(health::readiness_check))
}
