use axum::{
    middleware,
    routing::{get, post},
    Router,
};

use crate::{
    handlers::answers,
    middleware::{auth::require_auth, rate_limit::rate_limit_auth},
    state::AppState,
};

pub fn router(state: AppState) -> Router<AppState> {
    let evaluate_route = Router::new()
        .route("/evaluate", post(answers::evaluate_answer))
        .route_layer(middleware::from_fn_with_state(state.clone(), rate_limit_auth));

    Router::new()
        .merge(evaluate_route)
        .route("/history", get(answers::get_history))
        .route("/weaknesses", get(answers::get_weaknesses))
        .route("/improvement", get(answers::get_improvement))
        .route("/{id}", get(answers::get_evaluation_by_id))
        .route_layer(middleware::from_fn_with_state(state, require_auth))
}
