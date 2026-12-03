use async_trait::async_trait;
use chrono::Utc;
use futures_util::TryStreamExt;
use mongodb::{
    bson::{doc, oid::ObjectId, to_bson},
    options::{IndexOptions, ReplaceOptions},
    Collection, Database, IndexModel,
};

use crate::{
    errors::{AppError, AppResult},
    models::{LearningLevel, LearningPlan, LearningProgress},
};

#[async_trait]
pub trait LearningRepository: Send + Sync {
    async fn find_plan_for_date(
        &self,
        user_id: &str,
        plan_date: &str,
        level: LearningLevel,
    ) -> AppResult<Option<LearningPlan>>;
    async fn find_latest_plan_for_date(
        &self,
        user_id: &str,
        plan_date: &str,
    ) -> AppResult<Option<LearningPlan>>;
    async fn find_plan_by_id(&self, id: &str) -> AppResult<Option<LearningPlan>>;
    async fn upsert_plan(&self, plan: LearningPlan) -> AppResult<LearningPlan>;
    async fn list_plans_since(
        &self,
        user_id: &str,
        since_date: &str,
    ) -> AppResult<Vec<LearningPlan>>;

    async fn get_or_init_progress(&self, user_id: &str) -> AppResult<LearningProgress>;
    async fn save_progress(&self, progress: LearningProgress) -> AppResult<LearningProgress>;
}

#[derive(Clone)]
pub struct MongoLearningRepository {
    plans: Collection<LearningPlan>,
    progress: Collection<LearningProgress>,
}

impl MongoLearningRepository {
    pub fn new(db: &Database) -> Self {
        Self {
            plans: db.collection::<LearningPlan>("learning_plans"),
            progress: db.collection::<LearningProgress>("learning_progress"),
        }
    }

    pub async fn ensure_indexes(&self) -> AppResult<()> {
        let plan_unique = IndexModel::builder()
            .keys(doc! { "user_id": 1, "plan_date": 1, "level": 1 })
            .options(IndexOptions::builder().unique(true).build())
            .build();
        self.plans.create_index(plan_unique).await?;

        let progress_unique = IndexModel::builder()
            .keys(doc! { "user_id": 1 })
            .options(IndexOptions::builder().unique(true).build())
            .build();
        self.progress.create_index(progress_unique).await?;

        Ok(())
    }
}

#[async_trait]
impl LearningRepository for MongoLearningRepository {
    async fn find_plan_for_date(
        &self,
        user_id: &str,
        plan_date: &str,
        level: LearningLevel,
    ) -> AppResult<Option<LearningPlan>> {
        let level_bson = to_bson(&level)
            .map_err(|e| AppError::Internal(format!("Level serialization error: {e}")))?;

        let plan = self
            .plans
            .find_one(doc! {
                "user_id": user_id,
                "plan_date": plan_date,
                "level": level_bson
            })
            .await?;
        Ok(plan)
    }

    async fn find_latest_plan_for_date(
        &self,
        user_id: &str,
        plan_date: &str,
    ) -> AppResult<Option<LearningPlan>> {
        let plan = self
            .plans
            .find_one(doc! {
                "user_id": user_id,
                "plan_date": plan_date
            })
            .sort(doc! { "updated_at": -1 })
            .await?;
        Ok(plan)
    }

    async fn find_plan_by_id(&self, id: &str) -> AppResult<Option<LearningPlan>> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid plan ID format".to_string()))?;
        let plan = self.plans.find_one(doc! { "_id": oid }).await?;
        Ok(plan)
    }

    async fn upsert_plan(&self, mut plan: LearningPlan) -> AppResult<LearningPlan> {
        let level_bson = to_bson(&plan.level)
            .map_err(|e| AppError::Internal(format!("Level serialization error: {e}")))?;

        let filter = doc! {
            "user_id": &plan.user_id,
            "plan_date": &plan.plan_date,
            "level": level_bson
        };

        if let Some(existing) = self.plans.find_one(filter.clone()).await? {
            plan.id = existing.id;
        }

        self.plans
            .replace_one(filter, &plan)
            .with_options(ReplaceOptions::builder().upsert(true).build())
            .await?;

        if plan.id.is_none() {
            let level_bson = to_bson(&plan.level)
                .map_err(|e| AppError::Internal(format!("Level serialization error: {e}")))?;
            if let Some(stored) = self
                .plans
                .find_one(doc! {
                    "user_id": &plan.user_id,
                    "plan_date": &plan.plan_date,
                    "level": level_bson
                })
                .await?
            {
                plan.id = stored.id;
            }
        }

        Ok(plan)
    }

    async fn list_plans_since(
        &self,
        user_id: &str,
        since_date: &str,
    ) -> AppResult<Vec<LearningPlan>> {
        let cursor = self
            .plans
            .find(doc! {
                "user_id": user_id,
                "plan_date": { "$gte": since_date }
            })
            .sort(doc! { "plan_date": 1 })
            .await?;

        let plans: Vec<LearningPlan> = cursor.try_collect().await?;
        Ok(plans)
    }

    async fn get_or_init_progress(&self, user_id: &str) -> AppResult<LearningProgress> {
        if let Some(existing) = self.progress.find_one(doc! { "user_id": user_id }).await? {
            return Ok(existing);
        }

        let mut created = LearningProgress {
            id: None,
            user_id: user_id.to_string(),
            current_streak_days: 0,
            longest_streak_days: 0,
            last_active_date: None,
            completed_topics: vec![],
            total_tasks_completed: 0,
            updated_at: Utc::now(),
        };

        let res = self.progress.insert_one(&created).await?;
        created.id = res.inserted_id.as_object_id();
        Ok(created)
    }

    async fn save_progress(&self, progress: LearningProgress) -> AppResult<LearningProgress> {
        self.progress
            .replace_one(doc! { "user_id": &progress.user_id }, &progress)
            .with_options(ReplaceOptions::builder().upsert(true).build())
            .await?;
        Ok(progress)
    }
}
