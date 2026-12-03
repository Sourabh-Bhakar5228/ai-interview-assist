use std::time::Duration;

use mongodb::{bson::doc, options::ClientOptions, Client, Database};

use crate::errors::{AppError, AppResult};

#[derive(Clone, Debug)]
pub struct MongoDb {
    pub client: Client,
    pub db: Database,
}

impl MongoDb {
    /// Connect to MongoDB and verify connectivity with a `ping` command.
    pub async fn connect(uri: &str, db_name: &str, app_name: &str) -> AppResult<Self> {
        let mut options = ClientOptions::parse(uri)
            .await
            .map_err(|e| AppError::Database(format!("Failed to parse MongoDB URI: {e}")))?;

        options.app_name = Some(app_name.to_string());
        options.connect_timeout = Some(Duration::from_secs(10));
        options.server_selection_timeout = Some(Duration::from_secs(10));

        let client = Client::with_options(options)
            .map_err(|e| AppError::Database(format!("Failed to create MongoDB client: {e}")))?;

        let db = client.database(db_name);

        db.run_command(doc! { "ping": 1 })
            .await
            .map_err(|e| AppError::Database(format!("MongoDB ping failed: {e}")))?;

        tracing::info!(database = %db_name, "Connected to MongoDB");
        Ok(Self { client, db })
    }

    /// Ping MongoDB to verify liveness/readiness.
    pub async fn ping(&self) -> AppResult<()> {
        self.db
            .run_command(doc! { "ping": 1 })
            .await
            .map_err(|e| AppError::Database(format!("MongoDB health check failed: {e}")))?;
        Ok(())
    }
}
