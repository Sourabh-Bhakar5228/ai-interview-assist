use serde::Deserialize;

use crate::models::ParsedProject;

pub const RESUME_PARSER_PROMPT: &str = include_str!("../prompts/resume_parser.txt");
pub const ATS_GENERAL_PROMPT: &str = include_str!("../prompts/ats_general.txt");
pub const ATS_JOB_MATCH_PROMPT: &str = include_str!("../prompts/ats_job_match.txt");
pub const ATS_PROMPT_VERSION: &str = "ats-v1.0.0";

#[derive(Debug, Clone, Deserialize)]
pub struct StructuredResumeParsePayload {
    pub candidate_name: Option<String>,
    pub candidate_email: Option<String>,
    pub candidate_phone: Option<String>,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub experience: Vec<String>,
    #[serde(default)]
    pub projects: Vec<ParsedProject>,
    #[serde(default)]
    pub education: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawAtsAnalysisPayload {
    pub keyword_match_score: f64,
    pub skills_match_score: f64,
    pub experience_relevance_score: f64,
    pub formatting_score: f64,
    #[serde(default)]
    pub matched_keywords: Vec<String>,
    #[serde(default)]
    pub missing_keywords: Vec<String>,
    #[serde(default)]
    pub strengths: Vec<String>,
    #[serde(default)]
    pub weaknesses: Vec<String>,
    #[serde(default)]
    pub formatting_issues: Vec<String>,
    #[serde(default)]
    pub recommendations: Vec<String>,
}
