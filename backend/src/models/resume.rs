use chrono::{DateTime, Utc};
use mongodb::bson::oid::ObjectId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResumeFileType {
    Pdf,
    Docx,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedProject {
    pub name: String,
    pub description: String,
    pub technologies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeDocument {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub user_id: String,
    pub original_filename: String,
    pub file_type: ResumeFileType,
    pub file_size_bytes: u64,
    /// Private server-side storage path (never exposed publicly or in API responses).
    #[serde(skip_serializing)]
    pub storage_path: String,
    pub extracted_text: String,
    pub parsed_skills: Vec<String>,
    pub parsed_experience: Vec<String>,
    pub parsed_projects: Vec<ParsedProject>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ResumeDocument {
    pub fn id_hex(&self) -> Option<String> {
        self.id.map(|oid| oid.to_hex())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobDescriptionAnalysis {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub user_id: String,
    pub title: String,
    pub company: Option<String>,
    pub raw_text: String,
    pub required_skills: Vec<String>,
    pub preferred_skills: Vec<String>,
    pub key_responsibilities: Vec<String>,
    pub created_at: DateTime<Utc>,
}

impl JobDescriptionAnalysis {
    pub fn id_hex(&self) -> Option<String> {
        self.id.map(|oid| oid.to_hex())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeReport {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub user_id: String,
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

impl ResumeReport {
    pub fn id_hex(&self) -> Option<String> {
        self.id.map(|oid| oid.to_hex())
    }
}
