use axum::{
    middleware,
    routing::{get, post},
    Router,
};

use crate::{
    handlers::learning,
    middleware::{auth::require_auth, rate_limit::rate_limit_auth},
    state::AppState,
};

pub fn router(state: AppState) -> Router<AppState> {
    let plan_route = Router::new()
        .route("/plan", post(learning::generate_plan))
        .route_layer(middleware::from_fn_with_state(state.clone(), rate_limit_auth));

    Router::new()
        .merge(plan_route)
        .route("/recommendations", get(learning::get_recommendations))
        .route("/progress", get(learning::get_progress))
        .route("/complete", post(learning::complete_learning))
        .route("/weekly-report", get(learning::get_weekly_report))
        .route_layer(middleware::from_fn_with_state(state, require_auth))
}
