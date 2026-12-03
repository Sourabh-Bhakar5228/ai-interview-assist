use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use chrono::Utc;
use serde::Serialize;

use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: String,
    pub environment: String,
    pub version: &'static str,
    pub timestamp: String,
    pub uptime_seconds: i64,
}

#[derive(Debug, Serialize)]
pub struct DependencyStatus {
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ReadinessResponse {
    pub status: &'static str,
    pub service: String,
    pub timestamp: String,
    pub dependencies: DependenciesHealth,
}

#[derive(Debug, Serialize)]
pub struct DependenciesHealth {
    pub mongodb: DependencyStatus,
    pub redis: DependencyStatus,
}

/// Basic liveness probe (`GET /health` or `GET /api/v1/health`).
pub async fn health_check(State(state): State<AppState>) -> Json<HealthResponse> {
    let now = Utc::now();
    let uptime_seconds = (now - state.started_at).num_seconds();

    Json(HealthResponse {
        status: "ok",
        service: state.settings.app_name.clone(),
        environment: state.settings.app_env.clone(),
        version: env!("CARGO_PKG_VERSION"),
        timestamp: now.to_rfc3339(),
        uptime_seconds,
    })
}

/// Readiness probe checking MongoDB and Redis connectivity (`GET /health/ready` or `GET /api/v1/health/ready`).
pub async fn readiness_check(State(state): State<AppState>) -> impl IntoResponse {
    let mongo_fut = async {
        match &state.mongo {
            Some(mongo) => mongo.ping().await,
            None => Err(crate::errors::AppError::Database(
                "MongoDB not initialized".to_string(),
            )),
        }
    };

    let redis_fut = async {
        match &state.redis {
            Some(redis) => redis.ping().await,
            None => Err(crate::errors::AppError::Cache(
                "Redis not initialized".to_string(),
            )),
        }
    };

    let (mongo_res, redis_res) = tokio::join!(mongo_fut, redis_fut);

    let mongodb = match mongo_res {
        Ok(()) => DependencyStatus {
            status: "up",
            error: None,
        },
        Err(err) => DependencyStatus {
            status: "down",
            error: Some(err.to_string()),
        },
    };

    let redis = match redis_res {
        Ok(()) => DependencyStatus {
            status: "up",
            error: None,
        },
        Err(err) => DependencyStatus {
            status: "down",
            error: Some(err.to_string()),
        },
    };

    let all_up = mongodb.status == "up" && redis.status == "up";
    let status_code = if all_up {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    let body = ReadinessResponse {
        status: if all_up { "ready" } else { "degraded" },
        service: state.settings.app_name.clone(),
        timestamp: Utc::now().to_rfc3339(),
        dependencies: DependenciesHealth { mongodb, redis },
    };

    (status_code, Json(body))
}
