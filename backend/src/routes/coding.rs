use axum::{
    middleware,
    routing::{get, post},
    Router,
};

use crate::{
    handlers::coding,
    middleware::{auth::require_auth, rate_limit::rate_limit_auth},
    state::AppState,
};

pub fn router(state: AppState) -> Router<AppState> {
    let rate_limited_exec = Router::new()
        .route("/run", post(coding::run_code))
        .route("/submit", post(coding::submit_code))
        .route("/review", post(coding::review_code))
        .route_layer(middleware::from_fn_with_state(state.clone(), rate_limit_auth));

    let protected = Router::new()
        .merge(rate_limited_exec)
        .route("/submissions", get(coding::list_submissions))
        .route_layer(middleware::from_fn_with_state(state, require_auth));

    Router::new()
        .route("/problems", get(coding::list_problems))
        .route("/problems/{id}", get(coding::get_problem))
        .merge(protected)
}
