use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::models::{AtsMode, AtsReport, AtsResume, CandidateProfile, ParsedProject, ResumeFileType};

#[derive(Debug, Deserialize, Validate)]
pub struct ParseResumeRequest {
    #[validate(length(min = 1, message = "resume_id is required"))]
    pub resume_id: String,
}

#[derive(Debug, Deserialize, Validate)]
pub struct AnalyzeGeneralAtsRequest {
    #[validate(length(min = 1, message = "resume_id is required"))]
    pub resume_id: String,
}

#[derive(Debug, Deserialize, Validate)]
pub struct AnalyzeJobSpecificAtsRequest {
    #[validate(length(min = 1, message = "resume_id is required"))]
    pub resume_id: String,
    pub title: Option<String>,
    pub company: Option<String>,
    #[validate(length(min = 20, max = 30000, message = "job_description must be 20-30000 characters"))]
    pub job_description: String,
}

#[derive(Debug, Deserialize, Validate)]
pub struct ClaimResumeRequest {
    #[validate(length(min = 16, message = "session_token is required"))]
    pub session_token: String,
}

#[derive(Debug, Serialize)]
pub struct AtsResumeUploadResponse {
    pub resume_id: String,
    pub session_token: Option<String>,
    pub original_filename: String,
    pub file_type: ResumeFileType,
    pub file_size_bytes: u64,
    pub candidate_name: Option<String>,
    pub candidate_email: Option<String>,
    pub candidate_phone: Option<String>,
    pub skills: Vec<String>,
    pub experience: Vec<String>,
    pub projects: Vec<ParsedProject>,
    pub education: Vec<String>,
    pub extracted_text_preview: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl AtsResumeUploadResponse {
    pub fn from_resume(r: AtsResume, session_token: Option<String>) -> Self {
        let preview = r.extracted_text.chars().take(300).collect();
        Self {
            resume_id: r.id_hex().unwrap_or_default(),
            session_token,
            original_filename: r.original_filename,
            file_type: r.file_type,
            file_size_bytes: r.file_size_bytes,
            candidate_name: r.candidate_name,
            candidate_email: r.candidate_email,
            candidate_phone: r.candidate_phone,
            skills: r.skills,
            experience: r.experience,
            projects: r.projects,
            education: r.education,
            extracted_text_preview: preview,
            expires_at: r.expires_at,
            created_at: r.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AtsReportResponse {
    pub id: String,
    pub resume_id: String,
    pub mode: AtsMode,
    pub overall_score: u8,
    pub keyword_match_score: u8,
    pub skills_match_score: u8,
    pub experience_relevance_score: u8,
    pub formatting_score: u8,
    pub matched_keywords: Vec<String>,
    pub missing_keywords: Vec<String>,
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    pub formatting_issues: Vec<String>,
    pub recommendations: Vec<String>,
    pub disclaimer: String,
    pub model_used: String,
    pub prompt_version: String,
    pub deduplicated: bool,
    pub created_at: DateTime<Utc>,
}

impl AtsReportResponse {
    pub fn from_report(r: AtsReport, deduplicated: bool) -> Self {
        Self {
            id: r.id_hex().unwrap_or_default(),
            resume_id: r.resume_id.to_hex(),
            mode: r.mode,
            overall_score: r.overall_score,
            keyword_match_score: r.keyword_match_score,
            skills_match_score: r.skills_match_score,
            experience_relevance_score: r.experience_relevance_score,
            formatting_score: r.formatting_score,
            matched_keywords: r.matched_keywords,
            missing_keywords: r.missing_keywords,
            strengths: r.strengths,
            weaknesses: r.weaknesses,
            formatting_issues: r.formatting_issues,
            recommendations: r.recommendations,
            disclaimer: r.disclaimer,
            model_used: r.model_used,
            prompt_version: r.prompt_version,
            deduplicated,
            created_at: r.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CandidateProfileResponse {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
    pub experience: Vec<String>,
    pub technical_skills: Vec<String>,
    pub education: Vec<String>,
    pub projects: Vec<ParsedProject>,
    pub target_job_role: Option<String>,
    pub latest_resume_id: Option<String>,
    pub latest_ats_report_id: Option<String>,
    pub updated_at: DateTime<Utc>,
}

impl From<CandidateProfile> for CandidateProfileResponse {
    fn from(p: CandidateProfile) -> Self {
        Self {
            user_id: p.user_id.to_hex(),
            name: p.name,
            email: p.email,
            phone: p.phone,
            experience: p.experience,
            technical_skills: p.technical_skills,
            education: p.education,
            projects: p.projects,
            target_job_role: p.target_job_role,
            latest_resume_id: p.latest_resume_id.map(|id| id.to_hex()),
            latest_ats_report_id: p.latest_ats_report_id.map(|id| id.to_hex()),
            updated_at: p.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ClaimResumeResponse {
    pub claimed: bool,
    pub resume_id: String,
    pub ats_report_id: Option<String>,
    pub profile: CandidateProfileResponse,
}

#[derive(Debug, Serialize)]
pub struct ResumeHistoryItem {
    pub resume: AtsResumeUploadResponse,
    pub latest_report: Option<AtsReportResponse>,
}
