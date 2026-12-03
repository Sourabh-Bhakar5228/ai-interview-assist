use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::models::{
    Difficulty, InterviewMode, InterviewReport, InterviewStatus, InterviewType, LearningLevel,
    MockInterviewSession, TranscriptTurn,
};

#[derive(Debug, Deserialize, Validate)]
pub struct StartInterviewRequest {
    pub interview_type: InterviewType,
    #[validate(length(min = 2, max = 100, message = "job_role is required"))]
    pub job_role: String,
    pub experience_level: LearningLevel,
    pub difficulty: Difficulty,
    #[serde(default)]
    pub mode: InterviewMode,
    pub company: Option<String>,
    #[validate(range(min = 5, max = 120, message = "duration_minutes must be 5-120"))]
    pub duration_minutes: Option<u32>,
    #[validate(range(min = 1, max = 15, message = "max_questions must be 1-15"))]
    pub max_questions: Option<usize>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct SubmitInterviewAnswerRequest {
    #[validate(length(min = 1, message = "session_id is required"))]
    pub session_id: String,
    #[validate(length(min = 2, max = 15000, message = "answer must be 2-15000 characters"))]
    pub answer: String,
}

#[derive(Debug, Deserialize, Validate)]
pub struct EndInterviewRequest {
    #[validate(length(min = 1, message = "session_id is required"))]
    pub session_id: String,
}

#[derive(Debug, Deserialize, Default)]
pub struct InterviewHistoryQuery {
    pub page: Option<u64>,
    pub limit: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct MockInterviewResponse {
    pub id: String,
    pub user_id: String,
    pub interview_type: InterviewType,
    pub job_role: String,
    pub experience_level: LearningLevel,
    pub difficulty: Difficulty,
    pub mode: InterviewMode,
    pub company: Option<String>,
    pub status: InterviewStatus,
    pub duration_minutes: u32,
    pub remaining_seconds: i64,
    pub max_questions: usize,
    pub current_question_index: usize,
    pub current_question: Option<String>,
    pub transcript: Vec<TranscriptTurn>,
    pub report: Option<InterviewReport>,
    pub started_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
}

impl From<MockInterviewSession> for MockInterviewResponse {
    fn from(s: MockInterviewSession) -> Self {
        let now = Utc::now();
        let remaining_seconds = if s.status == InterviewStatus::InProgress {
            (s.expires_at - now).num_seconds().max(0)
        } else {
            0
        };
        let current_question = if s.status == InterviewStatus::InProgress {
            s.transcript
                .last()
                .filter(|t| t.answer.is_none())
                .map(|t| t.question.clone())
        } else {
            None
        };

        Self {
            id: s.id_hex().unwrap_or_default(),
            user_id: s.user_id,
            interview_type: s.interview_type,
            job_role: s.job_role,
            experience_level: s.experience_level,
            difficulty: s.difficulty,
            mode: s.mode,
            company: s.company,
            status: s.status,
            duration_minutes: s.duration_minutes,
            remaining_seconds,
            max_questions: s.max_questions,
            current_question_index: s.current_question_index,
            current_question,
            transcript: s.transcript,
            report: s.report,
            started_at: s.started_at,
            expires_at: s.expires_at,
            ended_at: s.ended_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PaginatedInterviewHistoryResponse {
    pub items: Vec<MockInterviewResponse>,
    pub total: u64,
    pub page: u64,
    pub limit: u64,
    pub total_pages: u64,
}
