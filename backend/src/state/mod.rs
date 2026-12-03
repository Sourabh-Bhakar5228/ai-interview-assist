use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::{
    config::Settings,
    database::{mongodb::MongoDb, redis::RedisCache},
    errors::AppResult,
    middleware::rate_limit::RateLimiter,
    repositories::{MongoTokenRepository, MongoUserRepository, TokenRepository, UserRepository},
    services::AuthService,
};

/// Centralized shared application state injected into Axum handlers.
#[derive(Clone)]
pub struct AppState {
    pub settings: Arc<Settings>,
    pub mongo: Option<MongoDb>,
    pub redis: Option<RedisCache>,
    pub http_client: reqwest::Client,
    pub auth_service: Arc<AuthService>,
    pub rate_limiter: Arc<RateLimiter>,
    pub started_at: DateTime<Utc>,
}

impl AppState {
    /// Initialize all backend dependencies (MongoDB, Redis, HTTP client, AuthService) and build `AppState`.
    pub async fn init(settings: Settings) -> AppResult<Self> {
        let mongo = MongoDb::connect(
            &settings.mongodb_uri,
            &settings.mongodb_db_name,
            &settings.app_name,
        )
        .await?;

        let redis = RedisCache::connect(&settings.redis_url).await?;

        let user_repo = MongoUserRepository::new(&mongo.db);
        user_repo.ensure_indexes().await?;

        let token_repo = MongoTokenRepository::new(&mongo.db);
        token_repo.ensure_indexes().await?;

        let http_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|e| crate::errors::AppError::Internal(format!("HTTP client error: {e}")))?;

        let settings_arc = Arc::new(settings);
        let auth_service = Arc::new(AuthService::new(
            Arc::new(user_repo),
            Arc::new(token_repo),
            Arc::clone(&settings_arc),
        ));
        let rate_limiter = Arc::new(RateLimiter::new(Some(redis.clone())));

        Ok(Self {
            settings: settings_arc,
            mongo: Some(mongo),
            redis: Some(redis),
            http_client,
            auth_service,
            rate_limiter,
            started_at: Utc::now(),
        })
    }

    /// Construct `AppState` with custom repository implementations (useful for unit/integration tests).
    pub fn for_tests(
        settings: Settings,
        users: Arc<dyn UserRepository>,
        tokens: Arc<dyn TokenRepository>,
    ) -> Self {
        let settings_arc = Arc::new(settings);
        let auth_service = Arc::new(AuthService::new(
            users,
            tokens,
            Arc::clone(&settings_arc),
        ));
        let rate_limiter = Arc::new(RateLimiter::new(None));

        Self {
            settings: settings_arc,
            mongo: None,
            redis: None,
            http_client: reqwest::Client::new(),
            auth_service,
            rate_limiter,
            started_at: Utc::now(),
        }
    }
}
