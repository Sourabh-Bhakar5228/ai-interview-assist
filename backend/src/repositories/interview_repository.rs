use async_trait::async_trait;
use futures_util::TryStreamExt;
use mongodb::{
    bson::{doc, oid::ObjectId},
    Collection, Database, IndexModel,
};

use crate::{
    errors::{AppError, AppResult},
    models::MockInterviewSession,
};

#[async_trait]
pub trait InterviewRepository: Send + Sync {
    async fn create(&self, session: MockInterviewSession) -> AppResult<MockInterviewSession>;
    async fn find_by_id(&self, id: &str) -> AppResult<Option<MockInterviewSession>>;
    async fn update(&self, session: MockInterviewSession) -> AppResult<MockInterviewSession>;
    async fn list_by_user(
        &self,
        user_id: &str,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<MockInterviewSession>, u64)>;
    async fn list_all_by_user(&self, user_id: &str) -> AppResult<Vec<MockInterviewSession>>;
}

#[derive(Clone)]
pub struct MongoInterviewRepository {
    collection: Collection<MockInterviewSession>,
}

impl MongoInterviewRepository {
    pub fn new(db: &Database) -> Self {
        Self {
            collection: db.collection::<MockInterviewSession>("mock_interviews"),
        }
    }

    pub async fn ensure_indexes(&self) -> AppResult<()> {
        let user_started_idx = IndexModel::builder()
            .keys(doc! { "user_id": 1, "started_at": -1 })
            .build();
        let status_idx = IndexModel::builder().keys(doc! { "status": 1 }).build();
        self.collection
            .create_indexes([user_started_idx, status_idx])
            .await?;
        Ok(())
    }
}

#[async_trait]
impl InterviewRepository for MongoInterviewRepository {
    async fn create(&self, mut session: MockInterviewSession) -> AppResult<MockInterviewSession> {
        let res = self.collection.insert_one(&session).await?;
        session.id = res.inserted_id.as_object_id();
        Ok(session)
    }

    async fn find_by_id(&self, id: &str) -> AppResult<Option<MockInterviewSession>> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid interview session ID".to_string()))?;
        let session = self.collection.find_one(doc! { "_id": oid }).await?;
        Ok(session)
    }

    async fn update(&self, session: MockInterviewSession) -> AppResult<MockInterviewSession> {
        let oid = session
            .id
            .ok_or_else(|| AppError::Internal("Session missing ObjectId".to_string()))?;

        self.collection
            .replace_one(doc! { "_id": oid }, &session)
            .await?;
        Ok(session)
    }

    async fn list_by_user(
        &self,
        user_id: &str,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<MockInterviewSession>, u64)> {
        let query = doc! { "user_id": user_id };
        let total = self.collection.count_documents(query.clone()).await?;
        let skip = page.saturating_sub(1) * limit;

        let cursor = self
            .collection
            .find(query)
            .sort(doc! { "started_at": -1 })
            .skip(skip)
            .limit(limit as i64)
            .await?;

        let items: Vec<MockInterviewSession> = cursor.try_collect().await?;
        Ok((items, total))
    }

    async fn list_all_by_user(&self, user_id: &str) -> AppResult<Vec<MockInterviewSession>> {
        let cursor = self
            .collection
            .find(doc! { "user_id": user_id })
            .sort(doc! { "started_at": 1 })
            .await?;
        let items: Vec<MockInterviewSession> = cursor.try_collect().await?;
        Ok(items)
    }
}
