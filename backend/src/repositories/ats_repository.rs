use async_trait::async_trait;
use chrono::Utc;
use futures_util::TryStreamExt;
use mongodb::{
    bson::{doc, oid::ObjectId},
    options::{IndexOptions, ReplaceOptions},
    Collection, Database, IndexModel,
};

use crate::{
    errors::{AppError, AppResult},
    models::{
        AtsJobDescription, AtsReport, AtsResume, CandidateProfile, ResumeAnalysisSession,
    },
};

#[async_trait]
pub trait AtsRepository: Send + Sync {
    async fn save_resume(&self, resume: AtsResume) -> AppResult<AtsResume>;
    async fn find_resume_by_id(&self, id: &str) -> AppResult<Option<AtsResume>>;
    async fn update_resume(&self, resume: AtsResume) -> AppResult<AtsResume>;
    async fn list_resumes_by_user(&self, user_id: &ObjectId) -> AppResult<Vec<AtsResume>>;
    async fn delete_expired_temp_resumes(&self) -> AppResult<Vec<String>>;

    async fn save_session(&self, session: ResumeAnalysisSession) -> AppResult<ResumeAnalysisSession>;
    async fn find_session_by_hash(
        &self,
        token_hash: &str,
    ) -> AppResult<Option<ResumeAnalysisSession>>;
    async fn update_session(&self, session: ResumeAnalysisSession) -> AppResult<()>;

    async fn save_jd(&self, jd: AtsJobDescription) -> AppResult<AtsJobDescription>;
    async fn claim_jd(&self, jd_id: &ObjectId, user_id: &ObjectId) -> AppResult<()>;

    async fn find_report_by_content_hash(
        &self,
        resume_id: &ObjectId,
        content_hash: &str,
    ) -> AppResult<Option<AtsReport>>;
    async fn save_report(&self, report: AtsReport) -> AppResult<AtsReport>;
    async fn find_report_by_id(&self, id: &str) -> AppResult<Option<AtsReport>>;
    async fn find_latest_report_by_resume(&self, resume_id: &ObjectId)
        -> AppResult<Option<AtsReport>>;
    async fn claim_report(&self, report_id: &ObjectId, user_id: &ObjectId) -> AppResult<()>;

    async fn find_profile_by_user(
        &self,
        user_id: &ObjectId,
    ) -> AppResult<Option<CandidateProfile>>;
    async fn upsert_profile(&self, profile: CandidateProfile) -> AppResult<CandidateProfile>;
}

#[derive(Clone)]
pub struct MongoAtsRepository {
    resumes: Collection<AtsResume>,
    sessions: Collection<ResumeAnalysisSession>,
    jds: Collection<AtsJobDescription>,
    reports: Collection<AtsReport>,
    profiles: Collection<CandidateProfile>,
}

impl MongoAtsRepository {
    pub fn new(db: &Database) -> Self {
        Self {
            resumes: db.collection::<AtsResume>("resumes"),
            sessions: db.collection::<ResumeAnalysisSession>("resume_analysis_sessions"),
            jds: db.collection::<AtsJobDescription>("job_descriptions"),
            reports: db.collection::<AtsReport>("ats_reports"),
            profiles: db.collection::<CandidateProfile>("candidate_profiles"),
        }
    }

    pub async fn ensure_indexes(&self) -> AppResult<()> {
        let resume_user_idx = IndexModel::builder()
            .keys(doc! { "user_id": 1, "created_at": -1 })
            .build();
        let resume_exp_idx = IndexModel::builder().keys(doc! { "expires_at": 1 }).build();
        self.resumes
            .create_indexes([resume_user_idx, resume_exp_idx])
            .await?;

        let sess_unique = IndexModel::builder()
            .keys(doc! { "session_token_hash": 1 })
            .options(IndexOptions::builder().unique(true).build())
            .build();
        let sess_exp = IndexModel::builder().keys(doc! { "expires_at": 1 }).build();
        self.sessions.create_indexes([sess_unique, sess_exp]).await?;

        let report_hash_idx = IndexModel::builder()
            .keys(doc! { "resume_id": 1, "content_hash": 1 })
            .build();
        let report_user_idx = IndexModel::builder()
            .keys(doc! { "user_id": 1, "created_at": -1 })
            .build();
        self.reports
            .create_indexes([report_hash_idx, report_user_idx])
            .await?;

        let profile_unique = IndexModel::builder()
            .keys(doc! { "user_id": 1 })
            .options(IndexOptions::builder().unique(true).build())
            .build();
        self.profiles.create_index(profile_unique).await?;

        Ok(())
    }
}

#[async_trait]
impl AtsRepository for MongoAtsRepository {
    async fn save_resume(&self, mut resume: AtsResume) -> AppResult<AtsResume> {
        let res = self.resumes.insert_one(&resume).await?;
        resume.id = res.inserted_id.as_object_id();
        Ok(resume)
    }

    async fn find_resume_by_id(&self, id: &str) -> AppResult<Option<AtsResume>> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid resume ID format".to_string()))?;
        Ok(self.resumes.find_one(doc! { "_id": oid }).await?)
    }

    async fn update_resume(&self, resume: AtsResume) -> AppResult<AtsResume> {
        let oid = resume
            .id
            .ok_or_else(|| AppError::Internal("Resume missing ObjectId".to_string()))?;
        self.resumes.replace_one(doc! { "_id": oid }, &resume).await?;
        Ok(resume)
    }

    async fn list_resumes_by_user(&self, user_id: &ObjectId) -> AppResult<Vec<AtsResume>> {
        let cursor = self
            .resumes
            .find(doc! { "user_id": user_id })
            .sort(doc! { "created_at": -1 })
            .await?;
        Ok(cursor.try_collect().await?)
    }

    async fn delete_expired_temp_resumes(&self) -> AppResult<Vec<String>> {
        let now = Utc::now();
        let cursor = self
            .resumes
            .find(doc! { "is_claimed": false })
            .await?;
        let all_unclaimed: Vec<AtsResume> = cursor.try_collect().await?;
        let mut deleted_paths = Vec::new();
        for r in all_unclaimed {
            if r.expires_at.map(|e| e < now).unwrap_or(false) {
                if let Some(oid) = r.id {
                    self.resumes.delete_one(doc! { "_id": oid }).await?;
                    deleted_paths.push(r.storage_path);
                }
            }
        }
        Ok(deleted_paths)
    }

    async fn save_session(
        &self,
        mut session: ResumeAnalysisSession,
    ) -> AppResult<ResumeAnalysisSession> {
        let res = self.sessions.insert_one(&session).await?;
        session.id = res.inserted_id.as_object_id();
        Ok(session)
    }

    async fn find_session_by_hash(
        &self,
        token_hash: &str,
    ) -> AppResult<Option<ResumeAnalysisSession>> {
        Ok(self
            .sessions
            .find_one(doc! { "session_token_hash": token_hash })
            .await?)
    }

    async fn update_session(&self, session: ResumeAnalysisSession) -> AppResult<()> {
        let oid = session
            .id
            .ok_or_else(|| AppError::Internal("Session missing ObjectId".to_string()))?;
        self.sessions.replace_one(doc! { "_id": oid }, &session).await?;
        Ok(())
    }

    async fn save_jd(&self, mut jd: AtsJobDescription) -> AppResult<AtsJobDescription> {
        let res = self.jds.insert_one(&jd).await?;
        jd.id = res.inserted_id.as_object_id();
        Ok(jd)
    }

    async fn claim_jd(&self, jd_id: &ObjectId, user_id: &ObjectId) -> AppResult<()> {
        self.jds
            .update_one(doc! { "_id": jd_id }, doc! { "$set": { "user_id": user_id } })
            .await?;
        Ok(())
    }

    async fn find_report_by_content_hash(
        &self,
        resume_id: &ObjectId,
        content_hash: &str,
    ) -> AppResult<Option<AtsReport>> {
        Ok(self
            .reports
            .find_one(doc! { "resume_id": resume_id, "content_hash": content_hash })
            .await?)
    }

    async fn save_report(&self, mut report: AtsReport) -> AppResult<AtsReport> {
        let res = self.reports.insert_one(&report).await?;
        report.id = res.inserted_id.as_object_id();
        Ok(report)
    }

    async fn find_report_by_id(&self, id: &str) -> AppResult<Option<AtsReport>> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid ATS report ID format".to_string()))?;
        Ok(self.reports.find_one(doc! { "_id": oid }).await?)
    }

    async fn find_latest_report_by_resume(
        &self,
        resume_id: &ObjectId,
    ) -> AppResult<Option<AtsReport>> {
        Ok(self
            .reports
            .find_one(doc! { "resume_id": resume_id })
            .sort(doc! { "created_at": -1 })
            .await?)
    }

    async fn claim_report(&self, report_id: &ObjectId, user_id: &ObjectId) -> AppResult<()> {
        self.reports
            .update_one(
                doc! { "_id": report_id },
                doc! { "$set": { "user_id": user_id } },
            )
            .await?;
        Ok(())
    }

    async fn find_profile_by_user(
        &self,
        user_id: &ObjectId,
    ) -> AppResult<Option<CandidateProfile>> {
        Ok(self.profiles.find_one(doc! { "user_id": user_id }).await?)
    }

    async fn upsert_profile(&self, mut profile: CandidateProfile) -> AppResult<CandidateProfile> {
        if let Some(existing) = self.find_profile_by_user(&profile.user_id).await? {
            profile.id = existing.id;
            profile.created_at = existing.created_at;
        }
        self.profiles
            .replace_one(doc! { "user_id": &profile.user_id }, &profile)
            .with_options(ReplaceOptions::builder().upsert(true).build())
            .await?;
        if profile.id.is_none() {
            if let Some(stored) = self.find_profile_by_user(&profile.user_id).await? {
                profile.id = stored.id;
            }
        }
        Ok(profile)
    }
}
