use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::models::{AnswerEvaluation, CriterionScores};

#[derive(Debug, Deserialize, Validate)]
pub struct EvaluateAnswerRequest {
    pub question_id: Option<String>,
    #[validate(length(min = 2, max = 80, message = "Topic is required"))]
    pub topic: Option<String>,
    #[validate(length(min = 10, message = "Question text must be at least 10 characters"))]
    pub question_text: Option<String>,
    #[validate(length(min = 10, max = 15000, message = "Answer must be 10-15000 characters"))]
    pub user_answer: String,
    /// Optional Gemini model override (validated server-side against allowed models).
    pub model: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct AnswerHistoryQuery {
    pub topic: Option<String>,
    pub page: Option<u64>,
    pub limit: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct AnswerEvaluationResponse {
    pub id: String,
    pub user_id: String,
    pub question_id: Option<String>,
    pub topic: String,
    pub question_text: String,
    pub user_answer: String,
    pub model_used: String,
    pub overall_score: u8,
    pub criterion_scores: CriterionScores,
    pub correctness_analysis: String,
    pub missing_concepts: Vec<String>,
    pub incorrect_statements: Vec<String>,
    pub improved_interview_ready_answer: String,
    pub simple_explanation: String,
    pub real_world_example: String,
    pub code_example: Option<String>,
    pub follow_up_questions: Vec<String>,
    pub recommended_topics: Vec<String>,
    pub communication_issues: Vec<String>,
    pub created_at: DateTime<Utc>,
}

impl From<AnswerEvaluation> for AnswerEvaluationResponse {
    fn from(a: AnswerEvaluation) -> Self {
        Self {
            id: a.id_hex().unwrap_or_default(),
            user_id: a.user_id,
            question_id: a.question_id,
            topic: a.topic,
            question_text: a.question_text,
            user_answer: a.user_answer,
            model_used: a.model_used,
            overall_score: a.overall_score,
            criterion_scores: a.criterion_scores,
            correctness_analysis: a.correctness_analysis,
            missing_concepts: a.missing_concepts,
            incorrect_statements: a.incorrect_statements,
            improved_interview_ready_answer: a.improved_interview_ready_answer,
            simple_explanation: a.simple_explanation,
            real_world_example: a.real_world_example,
            code_example: a.code_example,
            follow_up_questions: a.follow_up_questions,
            recommended_topics: a.recommended_topics,
            communication_issues: a.communication_issues,
            created_at: a.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PaginatedAnswerHistoryResponse {
    pub items: Vec<AnswerEvaluationResponse>,
    pub total: u64,
    pub page: u64,
    pub limit: u64,
    pub total_pages: u64,
}

#[derive(Debug, Serialize)]
pub struct FrequencyItem {
    pub label: String,
    pub count: u64,
}

#[derive(Debug, Serialize)]
pub struct WeaknessesResponse {
    pub total_evaluated: u64,
    pub repeated_mistakes: Vec<FrequencyItem>,
    pub weak_concepts: Vec<FrequencyItem>,
    pub communication_problems: Vec<FrequencyItem>,
    pub knowledge_gaps: Vec<String>,
    pub recommended_topics: Vec<FrequencyItem>,
}

#[derive(Debug, Serialize)]
pub struct ScoreTrendPoint {
    pub evaluation_id: String,
    pub topic: String,
    pub overall_score: u8,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct TopicAverage {
    pub topic: String,
    pub attempts: u64,
    pub average_score: f64,
}

#[derive(Debug, Serialize)]
pub struct ImprovementResponse {
    pub total_evaluated: u64,
    pub average_overall_score: f64,
    pub latest_score: Option<u8>,
    pub score_delta: Option<f64>,
    pub trend_direction: &'static str,
    pub criterion_averages: CriterionScores,
    pub recent_scores: Vec<ScoreTrendPoint>,
    pub by_topic: Vec<TopicAverage>,
}
