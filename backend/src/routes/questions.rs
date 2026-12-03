use axum::{
    middleware,
    routing::{get, post},
    Router,
};

use crate::{
    handlers::questions,
    middleware::auth::require_auth,
    state::AppState,
};

pub fn router(state: AppState) -> Router<AppState> {
    let protected = Router::new()
        .route("/", post(questions::create_question))
        .route("/generate", post(questions::generate_question))
        .route("/progress", get(questions::get_learning_progress))
        .route("/{id}/bookmark", post(questions::toggle_bookmark))
        .route("/{id}/complete", post(questions::toggle_completed))
        .route_layer(middleware::from_fn_with_state(state, require_auth));

    Router::new()
        .route("/", get(questions::list_questions))
        .route("/categories", get(questions::list_categories))
        .route("/topic/{topic}", get(questions::list_by_topic))
        .route("/{id}", get(questions::get_question))
        .merge(protected)
}
