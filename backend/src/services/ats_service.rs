use std::{path::PathBuf, sync::Arc};

use chrono::{Duration, Utc};
use mongodb::bson::oid::ObjectId;
use sha2::{Digest, Sha256};
use validator::Validate;

use crate::{
    ai::{
        evaluators::ats_evaluator::validate_ats_output,
        gemini::{AtsAiEngine, ATS_PROMPT_VERSION},
    },
    config::Settings,
    errors::{AppError, AppResult},
    models::{
        AtsJobDescription, AtsMode, AtsReport, AtsResume, CandidateProfile, ResumeAnalysisSession,
    },
    repositories::{AtsRepository, UserRepository},
    schemas::ats::{
        AnalyzeGeneralAtsRequest, AnalyzeJobSpecificAtsRequest, AtsReportResponse,
        AtsResumeUploadResponse, CandidateProfileResponse, ClaimResumeRequest, ClaimResumeResponse,
        ParseResumeRequest, ResumeHistoryItem,
    },
    services::password_service::{generate_opaque_token, hash_token},
    utils::resume_parser::{
        extract_text_from_resume, store_private_resume, validate_and_detect_file_type,
    },
};

#[derive(Clone)]
pub struct AtsService {
    ats_repo: Arc<dyn AtsRepository>,
    user_repo: Arc<dyn UserRepository>,
    ai: Arc<dyn AtsAiEngine>,
    settings: Arc<Settings>,
    storage_dir: PathBuf,
}

impl AtsService {
    pub fn new(
        ats_repo: Arc<dyn AtsRepository>,
        user_repo: Arc<dyn UserRepository>,
        ai: Arc<dyn AtsAiEngine>,
        settings: Arc<Settings>,
        storage_dir: PathBuf,
    ) -> Self {
        Self {
            ats_repo,
            user_repo,
            ai,
            settings,
            storage_dir,
        }
    }

    pub async fn upload_resume(
        &self,
        viewer_user_id: Option<&str>,
        original_filename: &str,
        bytes: &[u8],
    ) -> AppResult<AtsResumeUploadResponse> {
        let file_type = validate_and_detect_file_type(original_filename, bytes)?;
        let extracted_text = extract_text_from_resume(file_type, bytes)?;

        let owner_oid = viewer_user_id
            .map(ObjectId::parse_str)
            .transpose()
            .map_err(|_| AppError::BadRequest("Invalid user ID".to_string()))?;

        let folder_key = viewer_user_id.unwrap_or("temp");
        let storage_path =
            store_private_resume(&self.storage_dir, folder_key, file_type, bytes).await?;

        let parsed = self.ai.parse_structured_resume(&extracted_text).await?;
        let now = Utc::now();

        let (raw_session_token, session_token_hash, expires_at) = if owner_oid.is_none() {
            let raw = generate_opaque_token();
            let hashed = hash_token(&raw);
            (Some(raw), Some(hashed), Some(now + Duration::hours(24)))
        } else {
            (None, None, None)
        };

        let resume = AtsResume {
            id: None,
            user_id: owner_oid,
            session_id: session_token_hash.clone(),
            original_filename: sanitize_filename(original_filename),
            file_type,
            file_size_bytes: bytes.len() as u64,
            storage_path,
            extracted_text,
            candidate_name: parsed.candidate_name,
            candidate_email: parsed.candidate_email,
            candidate_phone: parsed.candidate_phone,
            skills: parsed.skills,
            experience: parsed.experience,
            projects: parsed.projects,
            education: parsed.education,
            is_claimed: owner_oid.is_some(),
            expires_at,
            created_at: now,
            updated_at: now,
        };

        let saved_resume = self.ats_repo.save_resume(resume).await?;

        if let (Some(token_hash), Some(exp), Some(resume_oid)) =
            (session_token_hash, expires_at, saved_resume.id)
        {
            self.ats_repo
                .save_session(ResumeAnalysisSession {
                    id: None,
                    session_token_hash: token_hash,
                    resume_id: resume_oid,
                    ats_report_id: None,
                    jd_id: None,
                    claimed_by_user_id: None,
                    expires_at: exp,
                    created_at: now,
                })
                .await?;
        }

        Ok(AtsResumeUploadResponse::from_resume(
            saved_resume,
            raw_session_token,
        ))
    }

    pub async fn parse_resume(
        &self,
        viewer_user_id: Option<&str>,
        session_token: Option<&str>,
        req: ParseResumeRequest,
    ) -> AppResult<AtsResumeUploadResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let (mut resume, _) = self
            .authorize_resume_access(&req.resume_id, viewer_user_id, session_token)
            .await?;

        let parsed = self
            .ai
            .parse_structured_resume(&resume.extracted_text)
            .await?;
        resume.candidate_name = parsed.candidate_name;
        resume.candidate_email = parsed.candidate_email;
        resume.candidate_phone = parsed.candidate_phone;
        resume.skills = parsed.skills;
        resume.experience = parsed.experience;
        resume.projects = parsed.projects;
        resume.education = parsed.education;
        resume.updated_at = Utc::now();

        let updated = self.ats_repo.update_resume(resume).await?;
        Ok(AtsResumeUploadResponse::from_resume(updated, None))
    }

    pub async fn analyze_general(
        &self,
        viewer_user_id: Option<&str>,
        session_token: Option<&str>,
        req: AnalyzeGeneralAtsRequest,
    ) -> AppResult<AtsReportResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let (resume, session_opt) = self
            .authorize_resume_access(&req.resume_id, viewer_user_id, session_token)
            .await?;
        let resume_oid = resume
            .id
            .ok_or_else(|| AppError::Internal("Resume missing ID".to_string()))?;

        let content_hash = compute_content_hash(&[
            "general",
            &resume.extracted_text,
            &self.settings.gemini_model,
            ATS_PROMPT_VERSION,
        ]);

        if let Some(existing) = self
            .ats_repo
            .find_report_by_content_hash(&resume_oid, &content_hash)
            .await?
        {
            return Ok(AtsReportResponse::from_report(existing, true));
        }

        let raw_ai = self.ai.analyze_general_ats(&resume.extracted_text).await?;
        let validated = validate_ats_output(raw_ai)?;

        let report = AtsReport {
            id: None,
            resume_id: resume_oid,
            user_id: resume.user_id,
            session_id: resume.session_id.clone(),
            mode: AtsMode::General,
            jd_id: None,
            content_hash,
            overall_score: validated.overall_score,
            keyword_match_score: validated.keyword_match_score,
            skills_match_score: validated.skills_match_score,
            experience_relevance_score: validated.experience_relevance_score,
            formatting_score: validated.formatting_score,
            matched_keywords: validated.matched_keywords,
            missing_keywords: validated.missing_keywords,
            strengths: validated.strengths,
            weaknesses: validated.weaknesses,
            formatting_issues: validated.formatting_issues,
            recommendations: validated.recommendations,
            disclaimer: validated.disclaimer,
            model_used: self.settings.gemini_model.clone(),
            prompt_version: ATS_PROMPT_VERSION.to_string(),
            created_at: Utc::now(),
        };

        let saved_report = self.ats_repo.save_report(report).await?;
        if let Some(mut sess) = session_opt {
            sess.ats_report_id = saved_report.id;
            self.ats_repo.update_session(sess).await?;
        }

        Ok(AtsReportResponse::from_report(saved_report, false))
    }

    pub async fn analyze_job_specific(
        &self,
        viewer_user_id: Option<&str>,
        session_token: Option<&str>,
        req: AnalyzeJobSpecificAtsRequest,
    ) -> AppResult<AtsReportResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let (resume, session_opt) = self
            .authorize_resume_access(&req.resume_id, viewer_user_id, session_token)
            .await?;
        let resume_oid = resume
            .id
            .ok_or_else(|| AppError::Internal("Resume missing ID".to_string()))?;

        let jd_text = req.job_description.trim();
        let content_hash = compute_content_hash(&[
            "job_specific",
            &resume.extracted_text,
            jd_text,
            &self.settings.gemini_model,
            ATS_PROMPT_VERSION,
        ]);

        if let Some(existing) = self
            .ats_repo
            .find_report_by_content_hash(&resume_oid, &content_hash)
            .await?
        {
            return Ok(AtsReportResponse::from_report(existing, true));
        }

        let saved_jd = self
            .ats_repo
            .save_jd(AtsJobDescription {
                id: None,
                user_id: resume.user_id,
                session_id: resume.session_id.clone(),
                title: req
                    .title
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Target Position")
                    .to_string(),
                company: req.company.map(|c| c.trim().to_string()),
                raw_text: jd_text.to_string(),
                created_at: Utc::now(),
            })
            .await?;

        let raw_ai = self
            .ai
            .analyze_job_specific_ats(&resume.extracted_text, jd_text)
            .await?;
        let validated = validate_ats_output(raw_ai)?;

        let report = AtsReport {
            id: None,
            resume_id: resume_oid,
            user_id: resume.user_id,
            session_id: resume.session_id.clone(),
            mode: AtsMode::JobSpecific,
            jd_id: saved_jd.id,
            content_hash,
            overall_score: validated.overall_score,
            keyword_match_score: validated.keyword_match_score,
            skills_match_score: validated.skills_match_score,
            experience_relevance_score: validated.experience_relevance_score,
            formatting_score: validated.formatting_score,
            matched_keywords: validated.matched_keywords,
            missing_keywords: validated.missing_keywords,
            strengths: validated.strengths,
            weaknesses: validated.weaknesses,
            formatting_issues: validated.formatting_issues,
            recommendations: validated.recommendations,
            disclaimer: validated.disclaimer,
            model_used: self.settings.gemini_model.clone(),
            prompt_version: ATS_PROMPT_VERSION.to_string(),
            created_at: Utc::now(),
        };

        let saved_report = self.ats_repo.save_report(report).await?;
        if let Some(mut sess) = session_opt {
            sess.ats_report_id = saved_report.id;
            sess.jd_id = saved_jd.id;
            self.ats_repo.update_session(sess).await?;
        }

        Ok(AtsReportResponse::from_report(saved_report, false))
    }

    pub async fn get_report(
        &self,
        report_id: &str,
        viewer_user_id: Option<&str>,
        session_token: Option<&str>,
    ) -> AppResult<AtsReportResponse> {
        let report = self
            .ats_repo
            .find_report_by_id(report_id)
            .await?
            .ok_or_else(|| AppError::NotFound("ATS report not found".to_string()))?;

        // Check authenticated owner
        if let (Some(uid), Some(owner)) = (viewer_user_id, report.user_id) {
            if owner.to_hex() == uid {
                return Ok(AtsReportResponse::from_report(report, false));
            }
        }

        // Check valid unexpired session token
        if let Some(raw_token) = session_token.filter(|t| !t.trim().is_empty()) {
            let sess = self.validate_session_token(raw_token).await?;
            if sess.resume_id == report.resume_id || sess.ats_report_id == report.id {
                return Ok(AtsReportResponse::from_report(report, false));
            }
        }

        if viewer_user_id.is_none() && session_token.is_none() {
            return Err(AppError::Unauthorized(
                "Authentication or session token required to access ATS report".to_string(),
            ));
        }

        Err(AppError::Forbidden(
            "You do not have access to this ATS report".to_string(),
        ))
    }

    pub async fn claim_resume(
        &self,
        user_id: &str,
        req: ClaimResumeRequest,
    ) -> AppResult<ClaimResumeResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let user_oid = ObjectId::parse_str(user_id)
            .map_err(|_| AppError::BadRequest("Invalid user ID".to_string()))?;

        let mut sess = self.validate_session_token(&req.session_token).await?;
        if let Some(claimed_by) = sess.claimed_by_user_id {
            if claimed_by != user_oid {
                return Err(AppError::Forbidden(
                    "This resume session was already claimed by another account".to_string(),
                ));
            }
        }

        let mut resume = self
            .ats_repo
            .find_resume_by_id(&sess.resume_id.to_hex())
            .await?
            .ok_or_else(|| AppError::NotFound("Temporary resume no longer exists".to_string()))?;

        resume.user_id = Some(user_oid);
        resume.is_claimed = true;
        resume.expires_at = None;
        resume.updated_at = Utc::now();
        let claimed_resume = self.ats_repo.update_resume(resume).await?;

        if let Some(report_oid) = sess.ats_report_id {
            self.ats_repo.claim_report(&report_oid, &user_oid).await?;
        }
        if let Some(jd_oid) = sess.jd_id {
            self.ats_repo.claim_jd(&jd_oid, &user_oid).await?;
        }

        sess.claimed_by_user_id = Some(user_oid);
        self.ats_repo.update_session(sess.clone()).await?;

        // Build or update CandidateProfile from parsed resume data
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

        let now = Utc::now();
        let profile = CandidateProfile {
            id: None,
            user_id: user_oid,
            name: claimed_resume
                .candidate_name
                .clone()
                .unwrap_or(user.name),
            email: user.email,
            phone: claimed_resume.candidate_phone.clone(),
            experience: claimed_resume.experience.clone(),
            technical_skills: if claimed_resume.skills.is_empty() {
                user.skills
            } else {
                claimed_resume.skills.clone()
            },
            education: claimed_resume.education.clone(),
            projects: claimed_resume.projects.clone(),
            target_job_role: user.target_role,
            latest_resume_id: claimed_resume.id,
            latest_ats_report_id: sess.ats_report_id,
            created_at: now,
            updated_at: now,
        };

        let saved_profile = self.ats_repo.upsert_profile(profile).await?;

        Ok(ClaimResumeResponse {
            claimed: true,
            resume_id: claimed_resume.id_hex().unwrap_or_default(),
            ats_report_id: sess.ats_report_id.map(|id| id.to_hex()),
            profile: CandidateProfileResponse::from(saved_profile),
        })
    }

    pub async fn get_candidate_profile(&self, user_id: &str) -> AppResult<CandidateProfileResponse> {
        let user_oid = ObjectId::parse_str(user_id)
            .map_err(|_| AppError::BadRequest("Invalid user ID".to_string()))?;

        if let Some(profile) = self.ats_repo.find_profile_by_user(&user_oid).await? {
            return Ok(CandidateProfileResponse::from(profile));
        }

        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

        let now = Utc::now();
        let fallback = CandidateProfile {
            id: None,
            user_id: user_oid,
            name: user.name,
            email: user.email,
            phone: None,
            experience: vec![],
            technical_skills: user.skills,
            education: vec![],
            projects: vec![],
            target_job_role: user.target_role,
            latest_resume_id: None,
            latest_ats_report_id: None,
            created_at: now,
            updated_at: now,
        };
        Ok(CandidateProfileResponse::from(fallback))
    }

    pub async fn get_resume_history(&self, user_id: &str) -> AppResult<Vec<ResumeHistoryItem>> {
        let user_oid = ObjectId::parse_str(user_id)
            .map_err(|_| AppError::BadRequest("Invalid user ID".to_string()))?;

        let resumes = self.ats_repo.list_resumes_by_user(&user_oid).await?;
        let mut items = Vec::with_capacity(resumes.len());
        for r in resumes {
            let latest_report = if let Some(rid) = r.id {
                self.ats_repo
                    .find_latest_report_by_resume(&rid)
                    .await?
                    .map(|rep| AtsReportResponse::from_report(rep, false))
            } else {
                None
            };
            items.push(ResumeHistoryItem {
                resume: AtsResumeUploadResponse::from_resume(r, None),
                latest_report,
            });
        }
        Ok(items)
    }

    pub async fn cleanup_expired_temp_files(&self) -> AppResult<usize> {
        let paths = self.ats_repo.delete_expired_temp_resumes().await?;
        let count = paths.len();
        for p in paths {
            let _ = tokio::fs::remove_file(p).await;
        }
        Ok(count)
    }

    async fn validate_session_token(&self, raw_token: &str) -> AppResult<ResumeAnalysisSession> {
        let token_hash = hash_token(raw_token.trim());
        let session = self
            .ats_repo
            .find_session_by_hash(&token_hash)
            .await?
            .ok_or_else(|| AppError::Unauthorized("Invalid temporary resume session".to_string()))?;

        if session.expires_at < Utc::now() {
            return Err(AppError::Unauthorized(
                "Temporary resume session has expired. Please upload your resume again."
                    .to_string(),
            ));
        }

        Ok(session)
    }

    async fn authorize_resume_access(
        &self,
        resume_id: &str,
        viewer_user_id: Option<&str>,
        session_token: Option<&str>,
    ) -> AppResult<(AtsResume, Option<ResumeAnalysisSession>)> {
        let resume = self
            .ats_repo
            .find_resume_by_id(resume_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Resume not found".to_string()))?;

        if let Some(exp) = resume.expires_at {
            if !resume.is_claimed && exp < Utc::now() {
                return Err(AppError::Unauthorized(
                    "Temporary resume has expired".to_string(),
                ));
            }
        }

        if let (Some(uid), Some(owner)) = (viewer_user_id, resume.user_id) {
            if owner.to_hex() == uid {
                return Ok((resume, None));
            }
        }

        if let Some(raw_token) = session_token.filter(|t| !t.trim().is_empty()) {
            let sess = self.validate_session_token(raw_token).await?;
            if Some(sess.resume_id) == resume.id {
                return Ok((resume, Some(sess)));
            }
        }

        if viewer_user_id.is_none() && session_token.is_none() {
            return Err(AppError::Unauthorized(
                "Authentication or X-Session-Token required".to_string(),
            ));
        }

        Err(AppError::Forbidden(
            "You do not have access to this resume".to_string(),
        ))
    }
}

fn compute_content_hash(parts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for p in parts {
        hasher.update(p.as_bytes());
        hasher.update(b"|");
    }
    hex::encode(hasher.finalize())
}

fn sanitize_filename(name: &str) -> String {
    PathBuf::from(name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("resume")
        .to_string()
}
