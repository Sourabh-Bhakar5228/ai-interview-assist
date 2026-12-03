use axum::{
    middleware,
    routing::{get, post},
    Router,
};

use crate::{
    handlers::auth,
    middleware::{auth::require_auth, rate_limit::rate_limit_auth},
    state::AppState,
};

pub fn router(state: AppState) -> Router<AppState> {
    let rate_limited = Router::new()
        .route("/register", post(auth::register))
        .route("/login", post(auth::login))
        .route("/refresh", post(auth::refresh))
        .route("/forgot-password", post(auth::forgot_password))
        .route("/reset-password", post(auth::reset_password))
        .route("/verify-email", post(auth::verify_email))
        .route_layer(middleware::from_fn_with_state(state.clone(), rate_limit_auth));

    let protected = Router::new()
        .route("/me", get(auth::me))
        .route_layer(middleware::from_fn_with_state(state, require_auth));

    Router::new()
        .merge(rate_limited)
        .merge(protected)
        .route("/logout", post(auth::logout))
}
