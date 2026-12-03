use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::models::{Difficulty, Question, UserQuestionProgress};

#[derive(Debug, Deserialize, Validate)]
pub struct CreateQuestionRequest {
    #[validate(length(min = 3, max = 200, message = "Title must be 3-200 characters"))]
    pub title: String,
    #[validate(length(min = 2, max = 80, message = "Topic is required"))]
    pub topic: String,
    #[validate(length(min = 2, max = 80, message = "Subtopic is required"))]
    pub subtopic: String,
    pub difficulty: Difficulty,
    #[validate(length(min = 10, message = "Question prompt must be at least 10 characters"))]
    pub question: String,
    #[validate(length(min = 10, message = "Simple explanation is required"))]
    pub simple_explanation: String,
    #[validate(length(min = 10, message = "Interview-ready answer is required"))]
    pub interview_ready_answer: String,
    #[validate(length(min = 5, message = "Real-world example is required"))]
    pub real_world_example: String,
    pub code_example: String,
    pub common_mistakes: Vec<String>,
    pub follow_up_questions: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct GenerateQuestionRequest {
    #[validate(length(min = 2, max = 80, message = "Topic is required"))]
    pub topic: String,
    #[validate(length(min = 2, max = 80, message = "Subtopic is required"))]
    pub subtopic: String,
    pub difficulty: Difficulty,
    #[serde(default = "default_save_generated")]
    pub save: bool,
    pub focus: Option<String>,
}

fn default_save_generated() -> bool {
    true
}

#[derive(Debug, Deserialize, Default)]
pub struct QuestionListQuery {
    pub q: Option<String>,
    pub topic: Option<String>,
    pub subtopic: Option<String>,
    pub difficulty: Option<Difficulty>,
    pub tag: Option<String>,
    pub bookmarked: Option<bool>,
    pub completed: Option<bool>,
    pub mine_only: Option<bool>,
    pub page: Option<u64>,
    pub limit: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct QuestionResponse {
    pub id: String,
    pub title: String,
    pub topic: String,
    pub subtopic: String,
    pub difficulty: Difficulty,
    pub question: String,
    pub simple_explanation: String,
    pub interview_ready_answer: String,
    pub real_world_example: String,
    pub code_example: String,
    pub common_mistakes: Vec<String>,
    pub follow_up_questions: Vec<String>,
    pub tags: Vec<String>,
    pub created_by: Option<String>,
    pub is_ai_generated: bool,
    pub is_bookmarked: bool,
    pub is_completed: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl QuestionResponse {
    pub fn from_question(q: Question, progress: Option<&UserQuestionProgress>) -> Self {
        Self {
            id: q.id_hex().unwrap_or_default(),
            title: q.title,
            topic: q.topic,
            subtopic: q.subtopic,
            difficulty: q.difficulty,
            question: q.question,
            simple_explanation: q.simple_explanation,
            interview_ready_answer: q.interview_ready_answer,
            real_world_example: q.real_world_example,
            code_example: q.code_example,
            common_mistakes: q.common_mistakes,
            follow_up_questions: q.follow_up_questions,
            tags: q.tags,
            created_by: q.created_by,
            is_ai_generated: q.is_ai_generated,
            is_bookmarked: progress.map(|p| p.is_bookmarked).unwrap_or(false),
            is_completed: progress.map(|p| p.is_completed).unwrap_or(false),
            created_at: q.created_at,
            updated_at: q.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PaginatedQuestionsResponse {
    pub items: Vec<QuestionResponse>,
    pub total: u64,
    pub page: u64,
    pub limit: u64,
    pub total_pages: u64,
}

#[derive(Debug, Serialize)]
pub struct ToggleProgressResponse {
    pub question_id: String,
    pub is_bookmarked: bool,
    pub is_completed: bool,
}

#[derive(Debug, Serialize)]
pub struct TopicProgress {
    pub topic: String,
    pub total: u64,
    pub completed: u64,
}

#[derive(Debug, Serialize)]
pub struct LearningProgressResponse {
    pub total_questions: u64,
    pub completed_count: u64,
    pub bookmarked_count: u64,
    pub completion_percentage: f64,
    pub by_topic: Vec<TopicProgress>,
}
