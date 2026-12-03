use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::{
    config::Settings,
    database::{mongodb::MongoDb, redis::RedisCache},
    errors::AppResult,
};

/// Centralized shared application state injected into Axum handlers.
#[derive(Clone)]
pub struct AppState {
    pub settings: Arc<Settings>,
    pub mongo: MongoDb,
    pub redis: RedisCache,
    pub http_client: reqwest::Client,
    pub started_at: DateTime<Utc>,
}

impl AppState {
    /// Initialize all backend dependencies (MongoDB, Redis, HTTP client) and build `AppState`.
    pub async fn init(settings: Settings) -> AppResult<Self> {
        let mongo = MongoDb::connect(
            &settings.mongodb_uri,
            &settings.mongodb_db_name,
            &settings.app_name,
        )
        .await?;

        let redis = RedisCache::connect(&settings.redis_url).await?;

        let http_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|e| crate::errors::AppError::Internal(format!("HTTP client error: {e}")))?;

        Ok(Self {
            settings: Arc::new(settings),
            mongo,
            redis,
            http_client,
            started_at: Utc::now(),
        })
    }
}
