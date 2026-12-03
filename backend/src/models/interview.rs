use chrono::{DateTime, Utc};
use mongodb::bson::oid::ObjectId;
use serde::{Deserialize, Serialize};

use crate::models::{Difficulty, LearningLevel};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterviewType {
    Technical,
    Hr,
    Javascript,
    React,
    Nodejs,
    MernFullStack,
    SystemDesign,
    ProjectBased,
    CompanySpecific,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum InterviewMode {
    #[default]
    Text,
    Voice,
    Video,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterviewStatus {
    InProgress,
    Completed,
    TimedOut,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptTurn {
    pub turn_index: usize,
    pub question: String,
    pub answer: Option<String>,
    pub score: Option<u8>,
    pub feedback: Option<String>,
    pub asked_at: DateTime<Utc>,
    pub answered_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterviewReport {
    pub final_score: u8,
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    pub recommended_revision_topics: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MockInterviewSession {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub user_id: String,
    pub interview_type: InterviewType,
    pub job_role: String,
    pub experience_level: LearningLevel,
    pub difficulty: Difficulty,
    pub mode: InterviewMode,
    pub company: Option<String>,
    pub status: InterviewStatus,
    pub duration_minutes: u32,
    pub max_questions: usize,
    pub current_question_index: usize,
    pub transcript: Vec<TranscriptTurn>,
    pub report: Option<InterviewReport>,
    pub started_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
}

impl MockInterviewSession {
    pub fn id_hex(&self) -> Option<String> {
        self.id.map(|oid| oid.to_hex())
    }
}
