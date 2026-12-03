use async_trait::async_trait;
use mongodb::{
    bson::{doc, oid::ObjectId},
    Collection, Database, IndexModel,
};

use crate::{
    errors::{AppError, AppResult},
    models::{JobDescriptionAnalysis, ResumeDocument, ResumeReport},
};

#[async_trait]
pub trait ResumeRepository: Send + Sync {
    async fn save_resume(&self, resume: ResumeDocument) -> AppResult<ResumeDocument>;
    async fn find_resume_by_id(&self, id: &str) -> AppResult<Option<ResumeDocument>>;
    async fn find_latest_resume_by_user(&self, user_id: &str) -> AppResult<Option<ResumeDocument>>;
    async fn update_resume(&self, resume: ResumeDocument) -> AppResult<ResumeDocument>;

    async fn save_jd(&self, jd: JobDescriptionAnalysis) -> AppResult<JobDescriptionAnalysis>;
    async fn find_jd_by_id(&self, id: &str) -> AppResult<Option<JobDescriptionAnalysis>>;
    async fn find_latest_jd_by_user(
        &self,
        user_id: &str,
    ) -> AppResult<Option<JobDescriptionAnalysis>>;

    async fn save_report(&self, report: ResumeReport) -> AppResult<ResumeReport>;
    async fn find_latest_report_by_user(&self, user_id: &str) -> AppResult<Option<ResumeReport>>;
}

#[derive(Clone)]
pub struct MongoResumeRepository {
    resumes: Collection<ResumeDocument>,
    jds: Collection<JobDescriptionAnalysis>,
    reports: Collection<ResumeReport>,
}

impl MongoResumeRepository {
    pub fn new(db: &Database) -> Self {
        Self {
            resumes: db.collection::<ResumeDocument>("resumes"),
            jds: db.collection::<JobDescriptionAnalysis>("job_descriptions"),
            reports: db.collection::<ResumeReport>("resume_reports"),
        }
    }

    pub async fn ensure_indexes(&self) -> AppResult<()> {
        let idx = IndexModel::builder()
            .keys(doc! { "user_id": 1, "created_at": -1 })
            .build();
        self.resumes.create_index(idx.clone()).await?;
        self.jds.create_index(idx.clone()).await?;
        self.reports.create_index(idx).await?;
        Ok(())
    }
}

#[async_trait]
impl ResumeRepository for MongoResumeRepository {
    async fn save_resume(&self, mut resume: ResumeDocument) -> AppResult<ResumeDocument> {
        let res = self.resumes.insert_one(&resume).await?;
        resume.id = res.inserted_id.as_object_id();
        Ok(resume)
    }

    async fn find_resume_by_id(&self, id: &str) -> AppResult<Option<ResumeDocument>> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid resume ID format".to_string()))?;
        Ok(self.resumes.find_one(doc! { "_id": oid }).await?)
    }

    async fn find_latest_resume_by_user(&self, user_id: &str) -> AppResult<Option<ResumeDocument>> {
        Ok(self
            .resumes
            .find_one(doc! { "user_id": user_id })
            .sort(doc! { "created_at": -1 })
            .await?)
    }

    async fn update_resume(&self, resume: ResumeDocument) -> AppResult<ResumeDocument> {
        let oid = resume
            .id
            .ok_or_else(|| AppError::Internal("Resume missing ObjectId".to_string()))?;
        self.resumes.replace_one(doc! { "_id": oid }, &resume).await?;
        Ok(resume)
    }

    async fn save_jd(&self, mut jd: JobDescriptionAnalysis) -> AppResult<JobDescriptionAnalysis> {
        let res = self.jds.insert_one(&jd).await?;
        jd.id = res.inserted_id.as_object_id();
        Ok(jd)
    }

    async fn find_jd_by_id(&self, id: &str) -> AppResult<Option<JobDescriptionAnalysis>> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid JD ID format".to_string()))?;
        Ok(self.jds.find_one(doc! { "_id": oid }).await?)
    }

    async fn find_latest_jd_by_user(
        &self,
        user_id: &str,
    ) -> AppResult<Option<JobDescriptionAnalysis>> {
        Ok(self
            .jds
            .find_one(doc! { "user_id": user_id })
            .sort(doc! { "created_at": -1 })
            .await?)
    }

    async fn save_report(&self, mut report: ResumeReport) -> AppResult<ResumeReport> {
        let res = self.reports.insert_one(&report).await?;
        report.id = res.inserted_id.as_object_id();
        Ok(report)
    }

    async fn find_latest_report_by_user(&self, user_id: &str) -> AppResult<Option<ResumeReport>> {
        Ok(self
            .reports
            .find_one(doc! { "user_id": user_id })
            .sort(doc! { "created_at": -1 })
            .await?)
    }
}
