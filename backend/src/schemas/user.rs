use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::models::user::{User, UserRole};

#[derive(Debug, Clone, Serialize)]
pub struct UserResponse {
    pub id: String,
    pub name: String,
    pub email: String,
    pub role: UserRole,
    pub is_verified: bool,
    pub experience: u32,
    pub target_role: Option<String>,
    pub skills: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<User> for UserResponse {
    fn from(user: User) -> Self {
        Self {
            id: user.id_hex().unwrap_or_default(),
            name: user.name,
            email: user.email,
            role: user.role,
            is_verified: user.is_verified,
            experience: user.experience,
            target_role: user.target_role,
            skills: user.skills,
            created_at: user.created_at,
            updated_at: user.updated_at,
        }
    }
}

#[derive(Debug, Deserialize, Validate)]
pub struct UpdateProfileRequest {
    #[validate(length(min = 2, max = 100, message = "Name must be 2-100 characters"))]
    pub name: Option<String>,
    #[validate(range(max = 60, message = "Experience must be 0-60 years"))]
    pub experience: Option<u32>,
    #[validate(length(max = 100, message = "Target role must be at most 100 characters"))]
    pub target_role: Option<String>,
    pub skills: Option<Vec<String>>,
}
