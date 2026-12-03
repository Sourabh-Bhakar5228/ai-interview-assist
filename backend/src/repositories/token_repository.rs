use async_trait::async_trait;
use chrono::Utc;
use mongodb::{
    bson::{doc, to_bson, Bson},
    options::IndexOptions,
    Collection, Database, IndexModel,
};

use crate::{
    errors::{AppError, AppResult},
    models::{ActionTokenPurpose, ActionTokenRecord, RefreshTokenRecord},
};

#[async_trait]
pub trait TokenRepository: Send + Sync {
    async fn store_refresh_token(&self, record: RefreshTokenRecord) -> AppResult<()>;
    async fn find_active_refresh_token(
        &self,
        token_hash: &str,
    ) -> AppResult<Option<RefreshTokenRecord>>;
    async fn revoke_refresh_token(&self, token_hash: &str) -> AppResult<()>;
    async fn revoke_all_user_refresh_tokens(&self, user_id: &str) -> AppResult<()>;

    async fn store_action_token(&self, record: ActionTokenRecord) -> AppResult<()>;
    async fn consume_action_token(
        &self,
        token_hash: &str,
        purpose: ActionTokenPurpose,
    ) -> AppResult<Option<ActionTokenRecord>>;
}

#[derive(Clone)]
pub struct MongoTokenRepository {
    refresh_tokens: Collection<RefreshTokenRecord>,
    action_tokens: Collection<ActionTokenRecord>,
}

impl MongoTokenRepository {
    pub fn new(db: &Database) -> Self {
        Self {
            refresh_tokens: db.collection::<RefreshTokenRecord>("refresh_tokens"),
            action_tokens: db.collection::<ActionTokenRecord>("action_tokens"),
        }
    }

    pub async fn ensure_indexes(&self) -> AppResult<()> {
        let refresh_idx = IndexModel::builder()
            .keys(doc! { "token_hash": 1 })
            .options(IndexOptions::builder().unique(true).build())
            .build();
        self.refresh_tokens.create_index(refresh_idx).await?;

        let action_idx = IndexModel::builder()
            .keys(doc! { "token_hash": 1 })
            .options(IndexOptions::builder().unique(true).build())
            .build();
        self.action_tokens.create_index(action_idx).await?;

        Ok(())
    }
}

#[async_trait]
impl TokenRepository for MongoTokenRepository {
    async fn store_refresh_token(&self, record: RefreshTokenRecord) -> AppResult<()> {
        self.refresh_tokens.insert_one(record).await?;
        Ok(())
    }

    async fn find_active_refresh_token(
        &self,
        token_hash: &str,
    ) -> AppResult<Option<RefreshTokenRecord>> {
        let record = self
            .refresh_tokens
            .find_one(doc! {
                "token_hash": token_hash,
                "revoked_at": Bson::Null,
            })
            .await?;

        Ok(record.filter(|r| r.expires_at > Utc::now()))
    }

    async fn revoke_refresh_token(&self, token_hash: &str) -> AppResult<()> {
        self.refresh_tokens
            .update_one(
                doc! { "token_hash": token_hash, "revoked_at": Bson::Null },
                doc! { "$set": { "revoked_at": Utc::now().to_rfc3339() } },
            )
            .await?;
        Ok(())
    }

    async fn revoke_all_user_refresh_tokens(&self, user_id: &str) -> AppResult<()> {
        self.refresh_tokens
            .update_many(
                doc! { "user_id": user_id, "revoked_at": Bson::Null },
                doc! { "$set": { "revoked_at": Utc::now().to_rfc3339() } },
            )
            .await?;
        Ok(())
    }

    async fn store_action_token(&self, record: ActionTokenRecord) -> AppResult<()> {
        self.action_tokens.insert_one(record).await?;
        Ok(())
    }

    async fn consume_action_token(
        &self,
        token_hash: &str,
        purpose: ActionTokenPurpose,
    ) -> AppResult<Option<ActionTokenRecord>> {
        let purpose_bson = to_bson(&purpose)
            .map_err(|e| AppError::Internal(format!("Failed to serialize purpose: {e}")))?;

        let record = self
            .action_tokens
            .find_one_and_update(
                doc! {
                    "token_hash": token_hash,
                    "purpose": purpose_bson,
                    "used_at": Bson::Null,
                },
                doc! { "$set": { "used_at": Utc::now().to_rfc3339() } },
            )
            .await?;

        Ok(record.filter(|r| r.expires_at > Utc::now()))
    }
}
