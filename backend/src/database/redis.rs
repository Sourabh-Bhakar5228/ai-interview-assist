use redis::{aio::ConnectionManager, Client};

use crate::errors::{AppError, AppResult};

#[derive(Clone)]
pub struct RedisCache {
    pub client: Client,
    pub manager: ConnectionManager,
}

impl RedisCache {
    /// Connect to Redis using an auto-reconnecting `ConnectionManager` and verify with `PING`.
    pub async fn connect(redis_url: &str) -> AppResult<Self> {
        let client = Client::open(redis_url)
            .map_err(|e| AppError::Cache(format!("Failed to create Redis client: {e}")))?;

        let manager = ConnectionManager::new(client.clone())
            .await
            .map_err(|e| AppError::Cache(format!("Failed to connect to Redis: {e}")))?;

        let cache = Self { client, manager };
        cache.ping().await?;

        tracing::info!("Connected to Redis");
        Ok(cache)
    }

    /// Ping Redis to verify liveness/readiness.
    pub async fn ping(&self) -> AppResult<()> {
        let mut conn = self.manager.clone();
        let pong: String = redis::cmd("PING")
            .query_async(&mut conn)
            .await
            .map_err(|e| AppError::Cache(format!("Redis ping failed: {e}")))?;

        if pong != "PONG" {
            return Err(AppError::Cache(format!(
                "Unexpected Redis PING response: {pong}"
            )));
        }
        Ok(())
    }
}
