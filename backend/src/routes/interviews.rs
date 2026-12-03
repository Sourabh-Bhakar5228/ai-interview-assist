use axum::{routing::get, Json, Router};
use serde_json::{json, Value};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/status", get(module_status))
}

async fn module_status() -> Json<Value> {
    Json(json!({ "module": "interviews", "status": "initialized" }))
}
