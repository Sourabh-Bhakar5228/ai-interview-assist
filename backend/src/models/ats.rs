use chrono::{DateTime, Utc};
use mongodb::bson::oid::ObjectId;
use serde::{Deserialize, Serialize};

use crate::models::{ParsedProject, ResumeFileType};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AtsMode {
    General,
    JobSpecific,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtsResume {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub user_id: Option<ObjectId>,
    pub session_id: Option<String>,
    pub original_filename: String,
    pub file_type: ResumeFileType,
    pub file_size_bytes: u64,
    #[serde(skip_serializing)]
    pub storage_path: String,
    pub extracted_text: String,
    pub candidate_name: Option<String>,
    pub candidate_email: Option<String>,
    pub candidate_phone: Option<String>,
    pub skills: Vec<String>,
    pub experience: Vec<String>,
    pub projects: Vec<ParsedProject>,
    pub education: Vec<String>,
    pub is_claimed: bool,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl AtsResume {
    pub fn id_hex(&self) -> Option<String> {
        self.id.map(|oid| oid.to_hex())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeAnalysisSession {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub session_token_hash: String,
    pub resume_id: ObjectId,
    pub ats_report_id: Option<ObjectId>,
    pub jd_id: Option<ObjectId>,
    pub claimed_by_user_id: Option<ObjectId>,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtsJobDescription {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub user_id: Option<ObjectId>,
    pub session_id: Option<String>,
    pub title: String,
    pub company: Option<String>,
    pub raw_text: String,
    pub created_at: DateTime<Utc>,
}

impl AtsJobDescription {
    pub fn id_hex(&self) -> Option<String> {
        self.id.map(|oid| oid.to_hex())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtsReport {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub resume_id: ObjectId,
    pub user_id: Option<ObjectId>,
    pub session_id: Option<String>,
    pub mode: AtsMode,
    pub jd_id: Option<ObjectId>,
    pub content_hash: String,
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
    pub created_at: DateTime<Utc>,
}

impl AtsReport {
    pub fn id_hex(&self) -> Option<String> {
        self.id.map(|oid| oid.to_hex())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateProfile {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub user_id: ObjectId,
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
    pub experience: Vec<String>,
    pub technical_skills: Vec<String>,
    pub education: Vec<String>,
    pub projects: Vec<ParsedProject>,
    pub target_job_role: Option<String>,
    pub latest_resume_id: Option<ObjectId>,
    pub latest_ats_report_id: Option<ObjectId>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
