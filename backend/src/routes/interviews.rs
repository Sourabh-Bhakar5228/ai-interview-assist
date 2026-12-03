use axum::{
    middleware,
    routing::{get, post},
    Router,
};

use crate::{
    handlers::interviews,
    middleware::{auth::require_auth, rate_limit::rate_limit_auth},
    state::AppState,
};

pub fn router(state: AppState) -> Router<AppState> {
    let rate_limited = Router::new()
        .route("/start", post(interviews::start_interview))
        .route("/answer", post(interviews::submit_answer))
        .route_layer(middleware::from_fn_with_state(state.clone(), rate_limit_auth));

    let protected = Router::new()
        .merge(rate_limited)
        .route("/end", post(interviews::end_interview))
        .route("/history", get(interviews::get_history))
        .route("/{id}", get(interviews::get_interview))
        .route("/{id}/ice-config", get(interviews::get_ice_config))
        .route_layer(middleware::from_fn_with_state(state, require_auth));

    Router::new()
        .merge(protected)
        .route("/{id}/ws", get(interviews::interview_ws))
}
