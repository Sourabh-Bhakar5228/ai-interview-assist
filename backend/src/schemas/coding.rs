use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::models::{
    CodeReviewFeedback, CodingLanguage, CodingProblem, CodingSubmission, Difficulty,
    SubmissionStatus, TestCase, TestCaseResult,
};

#[derive(Debug, Deserialize, Default)]
pub struct ProblemListQuery {
    pub difficulty: Option<Difficulty>,
    pub topic: Option<String>,
    pub page: Option<u64>,
    pub limit: Option<u64>,
}

#[derive(Debug, Deserialize, Default)]
pub struct SubmissionListQuery {
    pub problem_id: Option<String>,
    pub page: Option<u64>,
    pub limit: Option<u64>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct RunCodeRequest {
    pub problem_id: Option<String>,
    pub language: CodingLanguage,
    #[validate(length(min = 1, max = 50000, message = "Code must be 1-50000 characters"))]
    pub code: String,
    pub stdin: Option<String>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct SubmitCodeRequest {
    #[validate(length(min = 1, message = "problem_id is required"))]
    pub problem_id: String,
    pub language: CodingLanguage,
    #[validate(length(min = 1, max = 50000, message = "Code must be 1-50000 characters"))]
    pub code: String,
}

#[derive(Debug, Deserialize, Validate)]
pub struct ReviewCodeRequest {
    pub problem_id: Option<String>,
    pub language: CodingLanguage,
    #[validate(length(min = 1, max = 50000, message = "Code must be 1-50000 characters"))]
    pub code: String,
    pub problem_statement: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CodingProblemResponse {
    pub id: String,
    pub title: String,
    pub slug: String,
    pub difficulty: Difficulty,
    pub topic: String,
    pub statement: String,
    pub constraints: Vec<String>,
    pub starter_code: HashMap<String, String>,
    pub sample_test_cases: Vec<TestCase>,
    pub time_limit_ms: u64,
    pub memory_limit_mb: u64,
    pub created_at: DateTime<Utc>,
}

impl From<CodingProblem> for CodingProblemResponse {
    fn from(p: CodingProblem) -> Self {
        let id = p.id_hex().unwrap_or_default();
        let sample_test_cases = p
            .test_cases
            .into_iter()
            .filter(|tc| tc.is_sample)
            .collect();
        Self {
            id,
            title: p.title,
            slug: p.slug,
            difficulty: p.difficulty,
            topic: p.topic,
            statement: p.statement,
            constraints: p.constraints,
            starter_code: p.starter_code,
            sample_test_cases,
            time_limit_ms: p.time_limit_ms,
            memory_limit_mb: p.memory_limit_mb,
            created_at: p.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PaginatedProblemsResponse {
    pub items: Vec<CodingProblemResponse>,
    pub total: u64,
    pub page: u64,
    pub limit: u64,
    pub total_pages: u64,
}

#[derive(Debug, Serialize)]
pub struct RunCodeResponse {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub timed_out: bool,
    pub execution_time_ms: u64,
    pub test_results: Vec<TestCaseResult>,
}

#[derive(Debug, Serialize)]
pub struct SubmissionResponse {
    pub id: String,
    pub user_id: String,
    pub problem_id: String,
    pub language: CodingLanguage,
    pub code: String,
    pub status: SubmissionStatus,
    pub passed_count: usize,
    pub total_count: usize,
    pub execution_time_ms: u64,
    pub memory_limit_mb: u64,
    pub test_results: Vec<TestCaseResult>,
    pub ai_review: Option<CodeReviewFeedback>,
    pub created_at: DateTime<Utc>,
}

impl From<CodingSubmission> for SubmissionResponse {
    fn from(s: CodingSubmission) -> Self {
        Self {
            id: s.id_hex().unwrap_or_default(),
            user_id: s.user_id,
            problem_id: s.problem_id,
            language: s.language,
            code: s.code,
            status: s.status,
            passed_count: s.passed_count,
            total_count: s.total_count,
            execution_time_ms: s.execution_time_ms,
            memory_limit_mb: s.memory_limit_mb,
            test_results: s.test_results,
            ai_review: s.ai_review,
            created_at: s.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PaginatedSubmissionsResponse {
    pub items: Vec<SubmissionResponse>,
    pub total: u64,
    pub page: u64,
    pub limit: u64,
    pub total_pages: u64,
}
