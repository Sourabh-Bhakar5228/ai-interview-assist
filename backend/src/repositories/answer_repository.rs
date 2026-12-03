use async_trait::async_trait;
use futures_util::TryStreamExt;
use mongodb::{
    bson::{doc, oid::ObjectId},
    Collection, Database, IndexModel,
};

use crate::{
    errors::{AppError, AppResult},
    models::AnswerEvaluation,
};

#[async_trait]
pub trait AnswerRepository: Send + Sync {
    async fn create(&self, evaluation: AnswerEvaluation) -> AppResult<AnswerEvaluation>;
    async fn find_by_id(&self, id: &str) -> AppResult<Option<AnswerEvaluation>>;
    async fn list_by_user(
        &self,
        user_id: &str,
        topic: Option<&str>,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<AnswerEvaluation>, u64)>;
    async fn list_all_by_user(&self, user_id: &str) -> AppResult<Vec<AnswerEvaluation>>;
}

#[derive(Clone)]
pub struct MongoAnswerRepository {
    collection: Collection<AnswerEvaluation>,
}

impl MongoAnswerRepository {
    pub fn new(db: &Database) -> Self {
        Self {
            collection: db.collection::<AnswerEvaluation>("answer_evaluations"),
        }
    }

    pub async fn ensure_indexes(&self) -> AppResult<()> {
        let user_created_idx = IndexModel::builder()
            .keys(doc! { "user_id": 1, "created_at": -1 })
            .build();
        let user_topic_idx = IndexModel::builder()
            .keys(doc! { "user_id": 1, "topic": 1 })
            .build();

        self.collection
            .create_indexes([user_created_idx, user_topic_idx])
            .await?;
        Ok(())
    }
}

#[async_trait]
impl AnswerRepository for MongoAnswerRepository {
    async fn create(&self, mut evaluation: AnswerEvaluation) -> AppResult<AnswerEvaluation> {
        let res = self.collection.insert_one(&evaluation).await?;
        evaluation.id = res.inserted_id.as_object_id();
        Ok(evaluation)
    }

    async fn find_by_id(&self, id: &str) -> AppResult<Option<AnswerEvaluation>> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid evaluation ID format".to_string()))?;
        let item = self.collection.find_one(doc! { "_id": oid }).await?;
        Ok(item)
    }

    async fn list_by_user(
        &self,
        user_id: &str,
        topic: Option<&str>,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<AnswerEvaluation>, u64)> {
        let mut query = doc! { "user_id": user_id };
        if let Some(t) = topic.filter(|s| !s.trim().is_empty()) {
            query.insert("topic", t.trim());
        }

        let total = self.collection.count_documents(query.clone()).await?;
        let skip = page.saturating_sub(1) * limit;

        let cursor = self
            .collection
            .find(query)
            .sort(doc! { "created_at": -1 })
            .skip(skip)
            .limit(limit as i64)
            .await?;

        let items: Vec<AnswerEvaluation> = cursor.try_collect().await?;
        Ok((items, total))
    }

    async fn list_all_by_user(&self, user_id: &str) -> AppResult<Vec<AnswerEvaluation>> {
        let cursor = self
            .collection
            .find(doc! { "user_id": user_id })
            .sort(doc! { "created_at": 1 })
            .await?;
        let items: Vec<AnswerEvaluation> = cursor.try_collect().await?;
        Ok(items)
    }
}
