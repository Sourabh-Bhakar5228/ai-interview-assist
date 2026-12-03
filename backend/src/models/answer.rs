use chrono::{DateTime, Utc};
use mongodb::bson::oid::ObjectId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CriterionScores {
    pub technical_accuracy: u8,
    pub conceptual_understanding: u8,
    pub explanation_clarity: u8,
    pub completeness: u8,
    pub real_world_relevance: u8,
    pub interview_communication_quality: u8,
}

impl CriterionScores {
    /// Compute deterministic weighted overall score (0-100) on the server.
    pub fn compute_weighted_overall(&self) -> u8 {
        let weighted = (self.technical_accuracy as f64) * 0.25
            + (self.conceptual_understanding as f64) * 0.20
            + (self.completeness as f64) * 0.20
            + (self.explanation_clarity as f64) * 0.15
            + (self.real_world_relevance as f64) * 0.10
            + (self.interview_communication_quality as f64) * 0.10;
        weighted.round().clamp(0.0, 100.0) as u8
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnswerEvaluation {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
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

impl AnswerEvaluation {
    pub fn id_hex(&self) -> Option<String> {
        self.id.map(|oid| oid.to_hex())
    }
}
