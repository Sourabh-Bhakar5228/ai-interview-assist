use async_trait::async_trait;
use chrono::Utc;
use mongodb::{
    bson::{doc, oid::ObjectId, to_bson},
    options::{IndexOptions, ReturnDocument},
    Collection, Database, IndexModel,
};

use crate::{
    errors::{AppError, AppResult},
    models::User,
    schemas::user::UpdateProfileRequest,
};

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn create(&self, user: User) -> AppResult<User>;
    async fn find_by_email(&self, email: &str) -> AppResult<Option<User>>;
    async fn find_by_id(&self, id: &str) -> AppResult<Option<User>>;
    async fn update_profile(&self, id: &str, req: UpdateProfileRequest) -> AppResult<User>;
    async fn update_password(&self, id: &str, password_hash: &str) -> AppResult<()>;
    async fn mark_verified(&self, id: &str) -> AppResult<()>;
}

#[derive(Clone)]
pub struct MongoUserRepository {
    collection: Collection<User>,
}

impl MongoUserRepository {
    pub fn new(db: &Database) -> Self {
        Self {
            collection: db.collection::<User>("users"),
        }
    }

    pub async fn ensure_indexes(&self) -> AppResult<()> {
        let email_index = IndexModel::builder()
            .keys(doc! { "email": 1 })
            .options(IndexOptions::builder().unique(true).build())
            .build();

        self.collection.create_index(email_index).await?;
        Ok(())
    }
}

#[async_trait]
impl UserRepository for MongoUserRepository {
    async fn create(&self, mut user: User) -> AppResult<User> {
        let res = self.collection.insert_one(&user).await.map_err(|e| {
            let msg = e.to_string();
            if msg.contains("E11000") || msg.contains("duplicate key") {
                AppError::Conflict("An account with this email already exists".to_string())
            } else {
                AppError::Database(msg)
            }
        })?;

        user.id = res.inserted_id.as_object_id();
        Ok(user)
    }

    async fn find_by_email(&self, email: &str) -> AppResult<Option<User>> {
        let user = self
            .collection
            .find_one(doc! { "email": email.to_lowercase() })
            .await?;
        Ok(user)
    }

    async fn find_by_id(&self, id: &str) -> AppResult<Option<User>> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid user ID format".to_string()))?;
        let user = self.collection.find_one(doc! { "_id": oid }).await?;
        Ok(user)
    }

    async fn update_profile(&self, id: &str, req: UpdateProfileRequest) -> AppResult<User> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid user ID format".to_string()))?;

        let mut set_doc = doc! {
            "updated_at": Utc::now().to_rfc3339(),
        };

        if let Some(name) = req.name {
            set_doc.insert("name", name.trim().to_string());
        }
        if let Some(experience) = req.experience {
            set_doc.insert("experience", experience as i64);
        }
        if let Some(target_role) = req.target_role {
            set_doc.insert("target_role", target_role.trim().to_string());
        }
        if let Some(skills) = req.skills {
            let bson_skills = to_bson(&skills)
                .map_err(|e| AppError::Internal(format!("Failed to serialize skills: {e}")))?;
            set_doc.insert("skills", bson_skills);
        }

        let updated = self
            .collection
            .find_one_and_update(doc! { "_id": oid }, doc! { "$set": set_doc })
            .return_document(ReturnDocument::After)
            .await?
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

        Ok(updated)
    }

    async fn update_password(&self, id: &str, password_hash: &str) -> AppResult<()> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid user ID format".to_string()))?;

        let res = self
            .collection
            .update_one(
                doc! { "_id": oid },
                doc! {
                    "$set": {
                        "password_hash": password_hash,
                        "updated_at": Utc::now().to_rfc3339(),
                    }
                },
            )
            .await?;

        if res.matched_count == 0 {
            return Err(AppError::NotFound("User not found".to_string()));
        }
        Ok(())
    }

    async fn mark_verified(&self, id: &str) -> AppResult<()> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid user ID format".to_string()))?;

        let res = self
            .collection
            .update_one(
                doc! { "_id": oid },
                doc! {
                    "$set": {
                        "is_verified": true,
                        "updated_at": Utc::now().to_rfc3339(),
                    }
                },
            )
            .await?;

        if res.matched_count == 0 {
            return Err(AppError::NotFound("User not found".to_string()));
        }
        Ok(())
    }
}
