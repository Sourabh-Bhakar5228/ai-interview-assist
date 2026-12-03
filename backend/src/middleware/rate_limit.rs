use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use tokio::sync::Mutex;

use crate::{
    database::redis::RedisCache,
    errors::{AppError, AppResult},
    state::AppState,
};

#[derive(Clone)]
pub struct RateLimiter {
    redis: Option<RedisCache>,
    memory: Arc<Mutex<HashMap<String, (u64, Instant)>>>,
}

impl RateLimiter {
    pub fn new(redis: Option<RedisCache>) -> Self {
        Self {
            redis,
            memory: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn check(&self, key: &str, max_requests: u64, window_secs: u64) -> AppResult<()> {
        if let Some(redis) = &self.redis {
            let mut conn = redis.manager.clone();
            let count: u64 = redis::cmd("INCR")
                .arg(key)
                .query_async(&mut conn)
                .await
                .map_err(|e| AppError::Cache(format!("Rate limit INCR failed: {e}")))?;

            if count == 1 {
                let _: () = redis::cmd("EXPIRE")
                    .arg(key)
                    .arg(window_secs as i64)
                    .query_async(&mut conn)
                    .await
                    .map_err(|e| AppError::Cache(format!("Rate limit EXPIRE failed: {e}")))?;
            }

            if count > max_requests {
                return Err(AppError::TooManyRequests(
                    "Too many authentication requests. Please try again later.".to_string(),
                ));
            }
            return Ok(());
        }

        // In-memory fixed-window fallback (used in unit/integration tests without Redis)
        let mut map = self.memory.lock().await;
        let now = Instant::now();
        let window = Duration::from_secs(window_secs);

        let entry = map.entry(key.to_string()).or_insert((0, now));
        if now.duration_since(entry.1) >= window {
            *entry = (1, now);
        } else {
            entry.0 += 1;
        }

        if entry.0 > max_requests {
            return Err(AppError::TooManyRequests(
                "Too many authentication requests. Please try again later.".to_string(),
            ));
        }

        Ok(())
    }
}

/// Axum middleware that rate-limits authentication endpoints by client IP and path.
pub async fn rate_limit_auth(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let ip = request
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(str::trim)
        .or_else(|| {
            request
                .headers()
                .get("x-real-ip")
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
        })
        .unwrap_or("unknown");

    let path = request.uri().path();
    let key = format!("ratelimit:auth:{ip}:{path}");

    state
        .rate_limiter
        .check(
            &key,
            state.settings.auth_rate_limit_max_requests,
            state.settings.auth_rate_limit_window_secs,
        )
        .await?;

    Ok(next.run(request).await)
}
