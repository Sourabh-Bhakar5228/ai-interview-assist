use axum::{middleware, routing::get, Router};

use crate::{handlers::analytics, middleware::auth::require_auth, state::AppState};

pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/dashboard", get(analytics::get_dashboard))
        .route("/performance", get(analytics::get_performance))
        .route("/skills", get(analytics::get_skills))
        .route("/weekly", get(analytics::get_weekly))
        .route("/recommendations", get(analytics::get_recommendations))
        .route_layer(middleware::from_fn_with_state(state, require_auth))
}
