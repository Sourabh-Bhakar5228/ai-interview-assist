use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::models::{
    JobDescriptionAnalysis, ParsedProject, ResumeDocument, ResumeFileType, ResumeReport,
};

#[derive(Debug, Deserialize, Validate, Default)]
pub struct AnalyzeResumeRequest {
    pub resume_id: Option<String>,
    pub jd_id: Option<String>,
    pub job_description: Option<String>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct AnalyzeJdRequest {
    #[validate(length(min = 2, max = 120, message = "title is required"))]
    pub title: String,
    pub company: Option<String>,
    #[validate(length(min = 20, max = 30000, message = "job_description must be 20-30000 characters"))]
    pub job_description: String,
}

#[derive(Debug, Deserialize, Validate, Default)]
pub struct GenerateResumeQuestionsRequest {
    pub resume_id: Option<String>,
    pub jd_id: Option<String>,
    pub focus: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ResumeUploadResponse {
    pub id: String,
    pub original_filename: String,
    pub file_type: ResumeFileType,
    pub file_size_bytes: u64,
    pub extracted_text_preview: String,
    pub parsed_skills: Vec<String>,
    pub parsed_experience: Vec<String>,
    pub parsed_projects: Vec<ParsedProject>,
    pub created_at: DateTime<Utc>,
}

impl From<ResumeDocument> for ResumeUploadResponse {
    fn from(r: ResumeDocument) -> Self {
        let preview = r.extracted_text.chars().take(300).collect();
        Self {
            id: r.id_hex().unwrap_or_default(),
            original_filename: r.original_filename,
            file_type: r.file_type,
            file_size_bytes: r.file_size_bytes,
            extracted_text_preview: preview,
            parsed_skills: r.parsed_skills,
            parsed_experience: r.parsed_experience,
            parsed_projects: r.parsed_projects,
            created_at: r.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct JdAnalysisResponse {
    pub id: String,
    pub title: String,
    pub company: Option<String>,
    pub required_skills: Vec<String>,
    pub preferred_skills: Vec<String>,
    pub key_responsibilities: Vec<String>,
    pub created_at: DateTime<Utc>,
}

impl From<JobDescriptionAnalysis> for JdAnalysisResponse {
    fn from(j: JobDescriptionAnalysis) -> Self {
        Self {
            id: j.id_hex().unwrap_or_default(),
            title: j.title,
            company: j.company,
            required_skills: j.required_skills,
            preferred_skills: j.preferred_skills,
            key_responsibilities: j.key_responsibilities,
            created_at: j.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ResumeReportResponse {
    pub id: String,
    pub resume_id: String,
    pub jd_id: Option<String>,
    pub match_score: u8,
    pub resume_strengths: Vec<String>,
    pub missing_skills: Vec<String>,
    pub skill_gaps: Vec<String>,
    pub experience_questions: Vec<String>,
    pub project_questions: Vec<String>,
    pub technical_questions: Vec<String>,
    pub hr_questions: Vec<String>,
    pub preparation_roadmap: Vec<String>,
    pub created_at: DateTime<Utc>,
}

impl From<ResumeReport> for ResumeReportResponse {
    fn from(r: ResumeReport) -> Self {
        Self {
            id: r.id_hex().unwrap_or_default(),
            resume_id: r.resume_id,
            jd_id: r.jd_id,
            match_score: r.match_score,
            resume_strengths: r.resume_strengths,
            missing_skills: r.missing_skills,
            skill_gaps: r.skill_gaps,
            experience_questions: r.experience_questions,
            project_questions: r.project_questions,
            technical_questions: r.technical_questions,
            hr_questions: r.hr_questions,
            preparation_roadmap: r.preparation_roadmap,
            created_at: r.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct GeneratedResumeQuestionsResponse {
    pub experience_questions: Vec<String>,
    pub project_questions: Vec<String>,
    pub technical_questions: Vec<String>,
    pub hr_questions: Vec<String>,
}
