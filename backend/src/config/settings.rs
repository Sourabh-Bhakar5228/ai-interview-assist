use std::env;

use crate::errors::AppError;

#[derive(Debug, Clone)]
pub struct Settings {
    pub app_name: String,
    pub app_env: String,
    pub host: String,
    pub port: u16,
    pub cors_allowed_origins: Vec<String>,
    pub mongodb_uri: String,
    pub mongodb_db_name: String,
    pub redis_url: String,
    pub gemini_api_key: String,
    pub gemini_model: String,
    pub jwt_secret: String,
    pub jwt_access_expires_in_secs: u64,
    pub jwt_refresh_expires_in_secs: u64,
    pub auth_rate_limit_max_requests: u64,
    pub auth_rate_limit_window_secs: u64,
}

impl Settings {
    /// Load configuration from `.env` (if present) and environment variables.
    pub fn from_env() -> Result<Self, AppError> {
        let _ = dotenvy::dotenv();

        let app_name = env_or_default("APP_NAME", "InterviewIQ");
        let app_env = env_or_default("APP_ENV", "development");
        let host = env_or_default("HOST", "0.0.0.0");

        let port_raw = env_or_default("PORT", "8080");
        let port = port_raw
            .parse::<u16>()
            .map_err(|e| AppError::Config(format!("Invalid PORT '{port_raw}': {e}")))?;

        let cors_raw = env_or_default(
            "CORS_ALLOWED_ORIGINS",
            "http://localhost:3000,http://127.0.0.1:3000",
        );
        let cors_allowed_origins = cors_raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();

        let mongodb_uri = env_or_default("MONGODB_URI", "mongodb://localhost:27017");
        let mongodb_db_name = env_or_default("MONGODB_DB_NAME", "interviewiq");
        let redis_url = env_or_default("REDIS_URL", "redis://localhost:6379");

        let gemini_api_key = env::var("GEMINI_API_KEY").unwrap_or_default();
        let gemini_model = env_or_default("GEMINI_MODEL", "gemini-2.0-flash");

        let jwt_secret = env_or_default("JWT_SECRET", "dev_only_secret_replace_in_production");
        let jwt_access_expires_in_secs =
            parse_u64_env("JWT_ACCESS_EXPIRES_IN_SECS", "900")?;
        let jwt_refresh_expires_in_secs =
            parse_u64_env("JWT_REFRESH_EXPIRES_IN_SECS", "604800")?;
        let auth_rate_limit_max_requests =
            parse_u64_env("AUTH_RATE_LIMIT_MAX_REQUESTS", "10")?;
        let auth_rate_limit_window_secs =
            parse_u64_env("AUTH_RATE_LIMIT_WINDOW_SECS", "60")?;

        Ok(Self {
            app_name,
            app_env,
            host,
            port,
            cors_allowed_origins,
            mongodb_uri,
            mongodb_db_name,
            redis_url,
            gemini_api_key,
            gemini_model,
            jwt_secret,
            jwt_access_expires_in_secs,
            jwt_refresh_expires_in_secs,
            auth_rate_limit_max_requests,
            auth_rate_limit_window_secs,
        })
    }

    pub fn is_production(&self) -> bool {
        self.app_env.eq_ignore_ascii_case("production")
    }

    pub fn bind_address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

fn parse_u64_env(key: &str, default: &str) -> Result<u64, AppError> {
    let raw = env_or_default(key, default);
    raw.parse::<u64>()
        .map_err(|e| AppError::Config(format!("Invalid {key} '{raw}': {e}")))
}

fn env_or_default(key: &str, default: &str) -> String {
    env::var(key)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| default.to_string())
}
