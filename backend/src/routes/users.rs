use axum::{
    middleware,
    routing::{get, patch},
    Router,
};

use crate::{
    handlers::users,
    middleware::auth::require_auth,
    state::AppState,
};

pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/profile", get(users::get_profile).patch(users::update_profile))
        .route("/admin/ping", get(users::admin_ping))
        .route_layer(middleware::from_fn_with_state(state, require_auth))
}
