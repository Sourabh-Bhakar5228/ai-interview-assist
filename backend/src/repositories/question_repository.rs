use std::collections::HashMap;

use async_trait::async_trait;
use chrono::Utc;
use futures_util::TryStreamExt;
use mongodb::{
    bson::{doc, oid::ObjectId, to_bson, Bson, Document},
    options::IndexOptions,
    Collection, Database, IndexModel,
};

use crate::{
    errors::{AppError, AppResult},
    models::{Difficulty, Question, UserQuestionProgress},
};

#[derive(Debug, Clone, Default)]
pub struct QuestionFilter {
    pub search: Option<String>,
    pub topic: Option<String>,
    pub subtopic: Option<String>,
    pub difficulty: Option<Difficulty>,
    pub tag: Option<String>,
    pub viewer_user_id: Option<String>,
    pub mine_only: bool,
    pub only_question_ids: Option<Vec<String>>,
}

#[async_trait]
pub trait QuestionRepository: Send + Sync {
    async fn create(&self, question: Question) -> AppResult<Question>;
    async fn find_by_id(&self, id: &str) -> AppResult<Option<Question>>;
    async fn list(
        &self,
        filter: QuestionFilter,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<Question>, u64)>;

    async fn toggle_bookmark(
        &self,
        user_id: &str,
        question_id: &str,
    ) -> AppResult<UserQuestionProgress>;
    async fn toggle_completed(
        &self,
        user_id: &str,
        question_id: &str,
    ) -> AppResult<UserQuestionProgress>;
    async fn get_user_progress_map(
        &self,
        user_id: &str,
        question_ids: &[String],
    ) -> AppResult<HashMap<String, UserQuestionProgress>>;
    async fn get_all_user_progress(&self, user_id: &str) -> AppResult<Vec<UserQuestionProgress>>;
    async fn list_all_visible(&self, viewer_user_id: Option<&str>) -> AppResult<Vec<Question>>;
}

#[derive(Clone)]
pub struct MongoQuestionRepository {
    questions: Collection<Question>,
    progress: Collection<UserQuestionProgress>,
}

impl MongoQuestionRepository {
    pub fn new(db: &Database) -> Self {
        Self {
            questions: db.collection::<Question>("questions"),
            progress: db.collection::<UserQuestionProgress>("user_question_progress"),
        }
    }

    pub async fn ensure_indexes(&self) -> AppResult<()> {
        let topic_diff_idx = IndexModel::builder()
            .keys(doc! { "topic": 1, "difficulty": 1 })
            .build();
        let subtopic_idx = IndexModel::builder().keys(doc! { "subtopic": 1 }).build();
        let tags_idx = IndexModel::builder().keys(doc! { "tags": 1 }).build();
        let owner_idx = IndexModel::builder().keys(doc! { "created_by": 1 }).build();
        let text_idx = IndexModel::builder()
            .keys(doc! {
                "title": "text",
                "question": "text",
                "tags": "text",
                "topic": "text",
                "subtopic": "text"
            })
            .build();

        self.questions
            .create_indexes([topic_diff_idx, subtopic_idx, tags_idx, owner_idx, text_idx])
            .await?;

        let user_question_unique = IndexModel::builder()
            .keys(doc! { "user_id": 1, "question_id": 1 })
            .options(IndexOptions::builder().unique(true).build())
            .build();
        let bookmarked_idx = IndexModel::builder()
            .keys(doc! { "user_id": 1, "is_bookmarked": 1 })
            .build();
        let completed_idx = IndexModel::builder()
            .keys(doc! { "user_id": 1, "is_completed": 1 })
            .build();

        self.progress
            .create_indexes([user_question_unique, bookmarked_idx, completed_idx])
            .await?;

        Ok(())
    }

    fn build_query_doc(filter: &QuestionFilter) -> AppResult<Document> {
        let mut conditions: Vec<Document> = Vec::new();

        if filter.mine_only {
            if let Some(uid) = &filter.viewer_user_id {
                conditions.push(doc! { "created_by": uid });
            } else {
                // Unauthenticated user requesting mine_only -> match nothing
                conditions.push(doc! { "created_by": "__none__" });
            }
        } else if let Some(uid) = &filter.viewer_user_id {
            conditions.push(doc! {
                "$or": [
                    { "created_by": Bson::Null },
                    { "created_by": uid }
                ]
            });
        } else {
            conditions.push(doc! { "created_by": Bson::Null });
        }

        if let Some(topic) = &filter.topic {
            conditions.push(doc! {
                "topic": { "$regex": format!("^{}$", regex_escape(topic)), "$options": "i" }
            });
        }

        if let Some(subtopic) = &filter.subtopic {
            conditions.push(doc! {
                "subtopic": { "$regex": format!("^{}$", regex_escape(subtopic)), "$options": "i" }
            });
        }

        if let Some(difficulty) = filter.difficulty {
            let diff_bson = to_bson(&difficulty)
                .map_err(|e| AppError::Internal(format!("Difficulty serialization error: {e}")))?;
            conditions.push(doc! { "difficulty": diff_bson });
        }

        if let Some(tag) = &filter.tag {
            conditions.push(doc! {
                "tags": { "$regex": format!("^{}$", regex_escape(tag)), "$options": "i" }
            });
        }

        if let Some(search) = &filter.search {
            let pattern = regex_escape(search.trim());
            if !pattern.is_empty() {
                conditions.push(doc! {
                    "$or": [
                        { "title": { "$regex": &pattern, "$options": "i" } },
                        { "question": { "$regex": &pattern, "$options": "i" } },
                        { "topic": { "$regex": &pattern, "$options": "i" } },
                        { "subtopic": { "$regex": &pattern, "$options": "i" } },
                        { "tags": { "$regex": &pattern, "$options": "i" } }
                    ]
                });
            }
        }

        if let Some(ids) = &filter.only_question_ids {
            let oids: Vec<ObjectId> = ids
                .iter()
                .filter_map(|id| ObjectId::parse_str(id).ok())
                .collect();
            conditions.push(doc! { "_id": { "$in": oids } });
        }

        if conditions.is_empty() {
            Ok(doc! {})
        } else {
            Ok(doc! { "$and": conditions })
        }
    }
}

fn regex_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '.' | '+' | '*' | '?' | '^' | '$' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

#[async_trait]
impl QuestionRepository for MongoQuestionRepository {
    async fn create(&self, mut question: Question) -> AppResult<Question> {
        let res = self.questions.insert_one(&question).await?;
        question.id = res.inserted_id.as_object_id();
        Ok(question)
    }

    async fn find_by_id(&self, id: &str) -> AppResult<Option<Question>> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid question ID format".to_string()))?;
        let question = self.questions.find_one(doc! { "_id": oid }).await?;
        Ok(question)
    }

    async fn list(
        &self,
        filter: QuestionFilter,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<Question>, u64)> {
        let query = Self::build_query_doc(&filter)?;
        let total = self.questions.count_documents(query.clone()).await?;

        let skip = (page.saturating_sub(1)) * limit;
        let cursor = self
            .questions
            .find(query)
            .sort(doc! { "created_at": -1 })
            .skip(skip)
            .limit(limit as i64)
            .await?;

        let items: Vec<Question> = cursor.try_collect().await?;
        Ok((items, total))
    }

    async fn toggle_bookmark(
        &self,
        user_id: &str,
        question_id: &str,
    ) -> AppResult<UserQuestionProgress> {
        let existing = self
            .progress
            .find_one(doc! { "user_id": user_id, "question_id": question_id })
            .await?;

        let now = Utc::now();
        match existing {
            Some(mut record) => {
                record.is_bookmarked = !record.is_bookmarked;
                record.updated_at = now;
                self.progress
                    .update_one(
                        doc! { "user_id": user_id, "question_id": question_id },
                        doc! {
                            "$set": {
                                "is_bookmarked": record.is_bookmarked,
                                "updated_at": now.to_rfc3339()
                            }
                        },
                    )
                    .await?;
                Ok(record)
            }
            None => {
                let mut record = UserQuestionProgress {
                    id: None,
                    user_id: user_id.to_string(),
                    question_id: question_id.to_string(),
                    is_bookmarked: true,
                    is_completed: false,
                    completed_at: None,
                    updated_at: now,
                };
                let res = self.progress.insert_one(&record).await?;
                record.id = res.inserted_id.as_object_id();
                Ok(record)
            }
        }
    }

    async fn toggle_completed(
        &self,
        user_id: &str,
        question_id: &str,
    ) -> AppResult<UserQuestionProgress> {
        let existing = self
            .progress
            .find_one(doc! { "user_id": user_id, "question_id": question_id })
            .await?;

        let now = Utc::now();
        match existing {
            Some(mut record) => {
                record.is_completed = !record.is_completed;
                record.completed_at = if record.is_completed { Some(now) } else { None };
                record.updated_at = now;
                self.progress
                    .update_one(
                        doc! { "user_id": user_id, "question_id": question_id },
                        doc! {
                            "$set": {
                                "is_completed": record.is_completed,
                                "completed_at": record.completed_at.map(|d| d.to_rfc3339()),
                                "updated_at": now.to_rfc3339()
                            }
                        },
                    )
                    .await?;
                Ok(record)
            }
            None => {
                let mut record = UserQuestionProgress {
                    id: None,
                    user_id: user_id.to_string(),
                    question_id: question_id.to_string(),
                    is_bookmarked: false,
                    is_completed: true,
                    completed_at: Some(now),
                    updated_at: now,
                };
                let res = self.progress.insert_one(&record).await?;
                record.id = res.inserted_id.as_object_id();
                Ok(record)
            }
        }
    }

    async fn get_user_progress_map(
        &self,
        user_id: &str,
        question_ids: &[String],
    ) -> AppResult<HashMap<String, UserQuestionProgress>> {
        if question_ids.is_empty() {
            return Ok(HashMap::new());
        }

        let cursor = self
            .progress
            .find(doc! {
                "user_id": user_id,
                "question_id": { "$in": question_ids }
            })
            .await?;

        let records: Vec<UserQuestionProgress> = cursor.try_collect().await?;
        Ok(records
            .into_iter()
            .map(|r| (r.question_id.clone(), r))
            .collect())
    }

    async fn get_all_user_progress(&self, user_id: &str) -> AppResult<Vec<UserQuestionProgress>> {
        let cursor = self.progress.find(doc! { "user_id": user_id }).await?;
        let records: Vec<UserQuestionProgress> = cursor.try_collect().await?;
        Ok(records)
    }

    async fn list_all_visible(&self, viewer_user_id: Option<&str>) -> AppResult<Vec<Question>> {
        let query = match viewer_user_id {
            Some(uid) => doc! {
                "$or": [
                    { "created_by": Bson::Null },
                    { "created_by": uid }
                ]
            },
            None => doc! { "created_by": Bson::Null },
        };

        let cursor = self.questions.find(query).await?;
        let items: Vec<Question> = cursor.try_collect().await?;
        Ok(items)
    }
}
