use std::{path::PathBuf, sync::Arc};

use chrono::Utc;
use validator::Validate;

use crate::{
    ai::gemini::ResumeAnalyzer,
    errors::{AppError, AppResult},
    models::{JobDescriptionAnalysis, ResumeDocument, ResumeReport},
    repositories::ResumeRepository,
    schemas::resume::{
        AnalyzeJdRequest, AnalyzeResumeRequest, GenerateResumeQuestionsRequest,
        GeneratedResumeQuestionsResponse, JdAnalysisResponse, ResumeReportResponse,
        ResumeUploadResponse,
    },
    utils::resume_parser::{
        extract_text_from_resume, store_private_resume, validate_and_detect_file_type,
    },
};

#[derive(Clone)]
pub struct ResumeService {
    repo: Arc<dyn ResumeRepository>,
    analyzer: Arc<dyn ResumeAnalyzer>,
    storage_dir: PathBuf,
}

impl ResumeService {
    pub fn new(
        repo: Arc<dyn ResumeRepository>,
        analyzer: Arc<dyn ResumeAnalyzer>,
        storage_dir: PathBuf,
    ) -> Self {
        Self {
            repo,
            analyzer,
            storage_dir,
        }
    }

    pub async fn upload_resume(
        &self,
        user_id: &str,
        original_filename: &str,
        bytes: &[u8],
    ) -> AppResult<ResumeUploadResponse> {
        let file_type = validate_and_detect_file_type(original_filename, bytes)?;
        let extracted_text = extract_text_from_resume(file_type, bytes)?;
        let storage_path =
            store_private_resume(&self.storage_dir, user_id, file_type, bytes).await?;

        let parsed = self.analyzer.parse_resume(&extracted_text).await?;
        let now = Utc::now();

        let doc = ResumeDocument {
            id: None,
            user_id: user_id.to_string(),
            original_filename: sanitize_display_filename(original_filename),
            file_type,
            file_size_bytes: bytes.len() as u64,
            storage_path,
            extracted_text,
            parsed_skills: parsed.parsed_skills,
            parsed_experience: parsed.parsed_experience,
            parsed_projects: parsed.parsed_projects,
            created_at: now,
            updated_at: now,
        };

        let saved = self.repo.save_resume(doc).await?;
        Ok(ResumeUploadResponse::from(saved))
    }

    pub async fn analyze_jd(
        &self,
        user_id: &str,
        req: AnalyzeJdRequest,
    ) -> AppResult<JdAnalysisResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let parsed = self
            .analyzer
            .parse_jd(
                req.title.trim(),
                req.company.as_deref(),
                req.job_description.trim(),
            )
            .await?;

        let jd = JobDescriptionAnalysis {
            id: None,
            user_id: user_id.to_string(),
            title: req.title.trim().to_string(),
            company: req.company.map(|c| c.trim().to_string()),
            raw_text: req.job_description.trim().to_string(),
            required_skills: parsed.required_skills,
            preferred_skills: parsed.preferred_skills,
            key_responsibilities: parsed.key_responsibilities,
            created_at: Utc::now(),
        };

        let saved = self.repo.save_jd(jd).await?;
        Ok(JdAnalysisResponse::from(saved))
    }

    pub async fn analyze_resume(
        &self,
        user_id: &str,
        req: AnalyzeResumeRequest,
    ) -> AppResult<ResumeReportResponse> {
        let resume = self.resolve_user_resume(user_id, req.resume_id.as_deref()).await?;

        let (jd_id, jd_text) = if let Some(jid) = &req.jd_id {
            let jd = self
                .repo
                .find_jd_by_id(jid)
                .await?
                .ok_or_else(|| AppError::NotFound("Job description not found".to_string()))?;
            if jd.user_id != user_id {
                return Err(AppError::Forbidden(
                    "You do not have access to this job description".to_string(),
                ));
            }
            (jd.id_hex(), Some(jd.raw_text))
        } else if let Some(raw_jd) = req.job_description.filter(|s| !s.trim().is_empty()) {
            (None, Some(raw_jd))
        } else if let Some(latest_jd) = self.repo.find_latest_jd_by_user(user_id).await? {
            (latest_jd.id_hex(), Some(latest_jd.raw_text))
        } else {
            (None, None)
        };

        let comparison = self
            .analyzer
            .compare_and_generate_report(&resume.extracted_text, jd_text.as_deref(), None)
            .await?;

        let match_score = if comparison.match_score.is_finite() {
            comparison.match_score.round().clamp(0.0, 100.0) as u8
        } else {
            0
        };

        let report = ResumeReport {
            id: None,
            user_id: user_id.to_string(),
            resume_id: resume.id_hex().unwrap_or_default(),
            jd_id,
            match_score,
            resume_strengths: comparison.resume_strengths,
            missing_skills: comparison.missing_skills,
            skill_gaps: comparison.skill_gaps,
            experience_questions: comparison.experience_questions,
            project_questions: comparison.project_questions,
            technical_questions: comparison.technical_questions,
            hr_questions: comparison.hr_questions,
            preparation_roadmap: comparison.preparation_roadmap,
            created_at: Utc::now(),
        };

        let saved = self.repo.save_report(report).await?;
        Ok(ResumeReportResponse::from(saved))
    }

    pub async fn get_latest_report(&self, user_id: &str) -> AppResult<ResumeReportResponse> {
        let report = self
            .repo
            .find_latest_report_by_user(user_id)
            .await?
            .ok_or_else(|| {
                AppError::NotFound("No resume analysis report found yet".to_string())
            })?;
        Ok(ResumeReportResponse::from(report))
    }

    pub async fn generate_questions(
        &self,
        user_id: &str,
        req: GenerateResumeQuestionsRequest,
    ) -> AppResult<GeneratedResumeQuestionsResponse> {
        let resume = self.resolve_user_resume(user_id, req.resume_id.as_deref()).await?;
        let jd_text = if let Some(jid) = &req.jd_id {
            let jd = self
                .repo
                .find_jd_by_id(jid)
                .await?
                .ok_or_else(|| AppError::NotFound("Job description not found".to_string()))?;
            if jd.user_id != user_id {
                return Err(AppError::Forbidden(
                    "You do not have access to this job description".to_string(),
                ));
            }
            Some(jd.raw_text)
        } else {
            self.repo
                .find_latest_jd_by_user(user_id)
                .await?
                .map(|j| j.raw_text)
        };

        let comparison = self
            .analyzer
            .compare_and_generate_report(
                &resume.extracted_text,
                jd_text.as_deref(),
                req.focus.as_deref(),
            )
            .await?;

        Ok(GeneratedResumeQuestionsResponse {
            experience_questions: comparison.experience_questions,
            project_questions: comparison.project_questions,
            technical_questions: comparison.technical_questions,
            hr_questions: comparison.hr_questions,
        })
    }

    async fn resolve_user_resume(
        &self,
        user_id: &str,
        resume_id: Option<&str>,
    ) -> AppResult<ResumeDocument> {
        let resume = if let Some(rid) = resume_id {
            self.repo
                .find_resume_by_id(rid)
                .await?
                .ok_or_else(|| AppError::NotFound("Resume not found".to_string()))?
        } else {
            self.repo
                .find_latest_resume_by_user(user_id)
                .await?
                .ok_or_else(|| AppError::NotFound("No uploaded resume found".to_string()))?
        };

        if resume.user_id != user_id {
            return Err(AppError::Forbidden(
                "You do not have access to this resume".to_string(),
            ));
        }

        Ok(resume)
    }
}

fn sanitize_display_filename(name: &str) -> String {
    PathBuf::from(name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("resume")
        .to_string()
}
