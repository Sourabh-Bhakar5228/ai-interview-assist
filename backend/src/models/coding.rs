use std::collections::HashMap;

use chrono::{DateTime, Utc};
use mongodb::bson::oid::ObjectId;
use serde::{Deserialize, Serialize};

use crate::models::Difficulty;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CodingLanguage {
    JavaScript,
    TypeScript,
    Python,
    Rust,
}

impl CodingLanguage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::JavaScript => "javascript",
            Self::TypeScript => "typescript",
            Self::Python => "python",
            Self::Rust => "rust",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCase {
    pub input: String,
    pub expected_output: String,
    pub is_sample: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodingProblem {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub title: String,
    pub slug: String,
    pub difficulty: Difficulty,
    pub topic: String,
    pub statement: String,
    pub constraints: Vec<String>,
    pub starter_code: HashMap<String, String>,
    pub test_cases: Vec<TestCase>,
    pub time_limit_ms: u64,
    pub memory_limit_mb: u64,
    pub created_at: DateTime<Utc>,
}

impl CodingProblem {
    pub fn id_hex(&self) -> Option<String> {
        self.id.map(|oid| oid.to_hex())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubmissionStatus {
    Accepted,
    WrongAnswer,
    RuntimeError,
    TimeLimitExceeded,
    CompilationError,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCaseResult {
    pub index: usize,
    pub passed: bool,
    pub input: String,
    pub expected_output: String,
    pub actual_output: String,
    pub stderr: String,
    pub execution_time_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeReviewFeedback {
    pub logic_analysis: String,
    pub correctness: String,
    pub readability_score: u8,
    pub time_complexity: String,
    pub space_complexity: String,
    pub edge_cases: Vec<String>,
    pub optimizations: Vec<String>,
    pub overall_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodingSubmission {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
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

impl CodingSubmission {
    pub fn id_hex(&self) -> Option<String> {
        self.id.map(|oid| oid.to_hex())
    }
}
