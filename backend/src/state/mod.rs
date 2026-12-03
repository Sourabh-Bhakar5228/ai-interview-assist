use std::{path::PathBuf, sync::Arc};

use chrono::{DateTime, Utc};

use crate::{
    ai::{
        evaluators::{AnswerEvaluator, CodeReviewer},
        gemini::{
            AnalyticsAdvisor, AtsAiEngine, GeminiClient, LearningPlanGenerator, MockInterviewer,
            QuestionGenerator, ResumeAnalyzer,
        },
    },
    coding::{CodeSandbox, DockerSandbox},
    config::Settings,
    database::{mongodb::MongoDb, redis::RedisCache},
    errors::AppResult,
    interview::websocket::SignalingHub,
    middleware::rate_limit::RateLimiter,
    repositories::{
        AnalyticsRepository, AnswerRepository, AtsRepository, CodingRepository,
        InterviewRepository, LearningRepository, MongoAnalyticsRepository, MongoAnswerRepository,
        MongoAtsRepository, MongoCodingRepository, MongoInterviewRepository,
        MongoLearningRepository, MongoQuestionRepository, MongoResumeRepository,
        MongoTokenRepository, MongoUserRepository, QuestionRepository, ResumeRepository,
        TokenRepository, UserRepository,
    },
    services::{
        AnalyticsService, AnswerService, AtsService, AuthService, CodingService, InterviewService,
        LearningService, QuestionService, ResumeService,
    },
};

/// Centralized shared application state injected into Axum handlers.
#[derive(Clone)]
pub struct AppState {
    pub settings: Arc<Settings>,
    pub mongo: Option<MongoDb>,
    pub redis: Option<RedisCache>,
    pub http_client: reqwest::Client,
    pub auth_service: Arc<AuthService>,
    pub question_service: Arc<QuestionService>,
    pub answer_service: Arc<AnswerService>,
    pub learning_service: Arc<LearningService>,
    pub coding_service: Arc<CodingService>,
    pub interview_service: Arc<InterviewService>,
    pub resume_service: Arc<ResumeService>,
    pub ats_service: Arc<AtsService>,
    pub analytics_service: Arc<AnalyticsService>,
    pub signaling_hub: SignalingHub,
    pub rate_limiter: Arc<RateLimiter>,
    pub started_at: DateTime<Utc>,
}

impl AppState {
    /// Initialize all backend dependencies (MongoDB, Redis, HTTP client, Services) and build `AppState`.
    pub async fn init(settings: Settings) -> AppResult<Self> {
        let mongo = MongoDb::connect(
            &settings.mongodb_uri,
            &settings.mongodb_db_name,
            &settings.app_name,
        )
        .await?;

        let redis = RedisCache::connect(&settings.redis_url).await?;

        let user_repo = MongoUserRepository::new(&mongo.db);
        user_repo.ensure_indexes().await?;

        let token_repo = MongoTokenRepository::new(&mongo.db);
        token_repo.ensure_indexes().await?;

        let question_repo = MongoQuestionRepository::new(&mongo.db);
        question_repo.ensure_indexes().await?;

        let answer_repo = MongoAnswerRepository::new(&mongo.db);
        answer_repo.ensure_indexes().await?;

        let learning_repo = MongoLearningRepository::new(&mongo.db);
        learning_repo.ensure_indexes().await?;

        let coding_repo = MongoCodingRepository::new(&mongo.db);
        coding_repo.ensure_indexes_and_seed().await?;

        let interview_repo = MongoInterviewRepository::new(&mongo.db);
        interview_repo.ensure_indexes().await?;

        let resume_repo = MongoResumeRepository::new(&mongo.db);
        resume_repo.ensure_indexes().await?;

        let ats_repo = MongoAtsRepository::new(&mongo.db);
        ats_repo.ensure_indexes().await?;

        let http_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|e| crate::errors::AppError::Internal(format!("HTTP client error: {e}")))?;

        let settings_arc = Arc::new(settings);
        let user_repo_arc: Arc<dyn UserRepository> = Arc::new(user_repo);
        let auth_service = Arc::new(AuthService::new(
            Arc::clone(&user_repo_arc),
            Arc::new(token_repo),
            Arc::clone(&settings_arc),
        ));

        let gemini = GeminiClient::new(
            http_client.clone(),
            settings_arc.gemini_api_key.clone(),
            settings_arc.gemini_model.clone(),
        );
        let question_repo_arc: Arc<dyn QuestionRepository> = Arc::new(question_repo);
        let answer_repo_arc: Arc<dyn AnswerRepository> = Arc::new(answer_repo);

        let question_service = Arc::new(QuestionService::new(
            Arc::clone(&question_repo_arc),
            Arc::new(gemini.clone()),
        ));
        let answer_service = Arc::new(AnswerService::new(
            Arc::clone(&answer_repo_arc),
            Arc::clone(&question_repo_arc),
            Arc::new(gemini.clone()),
            Arc::clone(&settings_arc),
        ));
        let learning_service = Arc::new(LearningService::new(
            Arc::new(learning_repo),
            Arc::clone(&user_repo_arc),
            Arc::clone(&answer_repo_arc),
            question_repo_arc,
            Arc::new(gemini.clone()),
        ));
        let coding_service = Arc::new(CodingService::new(
            Arc::new(coding_repo),
            Arc::new(DockerSandbox),
            Arc::new(gemini.clone()),
        ));
        let interview_service = Arc::new(InterviewService::new(
            Arc::new(interview_repo),
            Arc::clone(&user_repo_arc),
            answer_repo_arc,
            Arc::new(gemini.clone()),
        ));
        let resume_service = Arc::new(ResumeService::new(
            Arc::new(resume_repo),
            Arc::new(gemini.clone()),
            PathBuf::from("private_uploads/resumes"),
        ));
        let ats_service = Arc::new(AtsService::new(
            Arc::new(ats_repo),
            user_repo_arc,
            Arc::new(gemini.clone()),
            Arc::clone(&settings_arc),
            PathBuf::from("private_uploads/resumes"),
        ));
        let analytics_repo = MongoAnalyticsRepository::new(&mongo.db);
        let analytics_service = Arc::new(AnalyticsService::new(
            Arc::new(analytics_repo),
            Arc::new(gemini),
        ));

        let rate_limiter = Arc::new(RateLimiter::new(Some(redis.clone())));

        Ok(Self {
            settings: settings_arc,
            mongo: Some(mongo),
            redis: Some(redis),
            http_client,
            auth_service,
            question_service,
            answer_service,
            learning_service,
            coding_service,
            interview_service,
            resume_service,
            ats_service,
            analytics_service,
            signaling_hub: SignalingHub::default(),
            rate_limiter,
            started_at: Utc::now(),
        })
    }

    /// Construct `AppState` with custom ATS & user dependencies (for ATS tests).
    pub fn for_tests_with_ats(
        settings: Settings,
        users: Arc<dyn UserRepository>,
        tokens: Arc<dyn TokenRepository>,
        ats_repo: Arc<dyn AtsRepository>,
        ats_ai: Arc<dyn AtsAiEngine>,
        storage_dir: PathBuf,
    ) -> Self {
        let settings_arc = Arc::new(settings.clone());
        let base = Self::for_tests(settings, Arc::clone(&users), tokens);
        let ats_service = Arc::new(AtsService::new(
            ats_repo,
            users,
            ats_ai,
            settings_arc,
            storage_dir,
        ));
        Self {
            ats_service,
            ..base
        }
    }

    /// Construct `AppState` with custom analytics dependencies (for analytics tests).
    pub fn for_tests_with_analytics(
        settings: Settings,
        users: Arc<dyn UserRepository>,
        tokens: Arc<dyn TokenRepository>,
        analytics_repo: Arc<dyn AnalyticsRepository>,
        advisor: Arc<dyn AnalyticsAdvisor>,
    ) -> Self {
        let base = Self::for_tests(settings, users, tokens);
        let analytics_service = Arc::new(AnalyticsService::new(analytics_repo, advisor));
        Self {
            analytics_service,
            ..base
        }
    }

    /// Construct `AppState` with custom resume/JD dependencies (for resume tests).
    pub fn for_tests_with_resumes(
        settings: Settings,
        users: Arc<dyn UserRepository>,
        tokens: Arc<dyn TokenRepository>,
        resume_repo: Arc<dyn ResumeRepository>,
        resume_analyzer: Arc<dyn ResumeAnalyzer>,
        storage_dir: PathBuf,
    ) -> Self {
        let base = Self::for_tests(settings, users, tokens);
        let resume_service = Arc::new(ResumeService::new(
            resume_repo,
            resume_analyzer,
            storage_dir,
        ));
        Self {
            resume_service,
            ..base
        }
    }

    /// Construct `AppState` with custom mock interview dependencies (for interview tests).
    pub fn for_tests_with_interviews(
        settings: Settings,
        users: Arc<dyn UserRepository>,
        tokens: Arc<dyn TokenRepository>,
        answers: Arc<dyn AnswerRepository>,
        interviews: Arc<dyn InterviewRepository>,
        mock_interviewer: Arc<dyn MockInterviewer>,
    ) -> Self {
        let base = Self::for_tests(settings, Arc::clone(&users), tokens);
        let interview_service = Arc::new(InterviewService::new(
            interviews,
            users,
            answers,
            mock_interviewer,
        ));
        Self {
            interview_service,
            ..base
        }
    }

    /// Construct `AppState` with custom coding dependencies (for coding tests).
    pub fn for_tests_with_coding(
        settings: Settings,
        users: Arc<dyn UserRepository>,
        tokens: Arc<dyn TokenRepository>,
        coding_repo: Arc<dyn CodingRepository>,
        sandbox: Arc<dyn CodeSandbox>,
        reviewer: Arc<dyn CodeReviewer>,
    ) -> Self {
        let base = Self::for_tests(settings, users, tokens);
        let coding_service = Arc::new(CodingService::new(coding_repo, sandbox, reviewer));
        Self {
            coding_service,
            ..base
        }
    }

    /// Construct `AppState` with custom learning dependencies (for learning tests).
    #[allow(clippy::too_many_arguments)]
    pub fn for_tests_with_learning(
        settings: Settings,
        users: Arc<dyn UserRepository>,
        tokens: Arc<dyn TokenRepository>,
        questions: Arc<dyn QuestionRepository>,
        generator: Arc<dyn QuestionGenerator>,
        answers: Arc<dyn AnswerRepository>,
        evaluator: Arc<dyn AnswerEvaluator>,
        learning_repo: Arc<dyn LearningRepository>,
        plan_generator: Arc<dyn LearningPlanGenerator>,
    ) -> Self {
        let settings_arc = Arc::new(settings);
        let auth_service = Arc::new(AuthService::new(
            Arc::clone(&users),
            tokens,
            Arc::clone(&settings_arc),
        ));
        let question_service = Arc::new(QuestionService::new(
            Arc::clone(&questions),
            generator,
        ));
        let answer_service = Arc::new(AnswerService::new(
            Arc::clone(&answers),
            Arc::clone(&questions),
            evaluator,
            Arc::clone(&settings_arc),
        ));
        let learning_service = Arc::new(LearningService::new(
            learning_repo,
            Arc::clone(&users),
            Arc::clone(&answers),
            questions,
            plan_generator,
        ));

        struct NoopCodingRepo;
        #[async_trait::async_trait]
        impl CodingRepository for NoopCodingRepo {
            async fn list_problems(
                &self,
                _d: Option<crate::models::Difficulty>,
                _t: Option<&str>,
                _p: u64,
                _l: u64,
            ) -> AppResult<(Vec<crate::models::CodingProblem>, u64)> {
                Ok((vec![], 0))
            }
            async fn find_problem_by_id(
                &self,
                _id: &str,
            ) -> AppResult<Option<crate::models::CodingProblem>> {
                Ok(None)
            }
            async fn create_submission(
                &self,
                s: crate::models::CodingSubmission,
            ) -> AppResult<crate::models::CodingSubmission> {
                Ok(s)
            }
            async fn list_submissions(
                &self,
                _u: &str,
                _p: Option<&str>,
                _pg: u64,
                _l: u64,
            ) -> AppResult<(Vec<crate::models::CodingSubmission>, u64)> {
                Ok((vec![], 0))
            }
        }
        struct NoopReviewer;
        #[async_trait::async_trait]
        impl CodeReviewer for NoopReviewer {
            async fn review_code(
                &self,
                _l: &str,
                _p: &str,
                _c: &str,
            ) -> AppResult<crate::models::CodeReviewFeedback> {
                Err(crate::errors::AppError::Config(
                    "CodeReviewer not configured".to_string(),
                ))
            }
        }
        let coding_service = Arc::new(CodingService::new(
            Arc::new(NoopCodingRepo),
            Arc::new(DockerSandbox),
            Arc::new(NoopReviewer),
        ));

        struct NoopInterviewRepo;
        #[async_trait::async_trait]
        impl InterviewRepository for NoopInterviewRepo {
            async fn create(
                &self,
                s: crate::models::MockInterviewSession,
            ) -> AppResult<crate::models::MockInterviewSession> {
                Ok(s)
            }
            async fn find_by_id(
                &self,
                _id: &str,
            ) -> AppResult<Option<crate::models::MockInterviewSession>> {
                Ok(None)
            }
            async fn update(
                &self,
                s: crate::models::MockInterviewSession,
            ) -> AppResult<crate::models::MockInterviewSession> {
                Ok(s)
            }
            async fn list_by_user(
                &self,
                _u: &str,
                _p: u64,
                _l: u64,
            ) -> AppResult<(Vec<crate::models::MockInterviewSession>, u64)> {
                Ok((vec![], 0))
            }
            async fn list_all_by_user(
                &self,
                _u: &str,
            ) -> AppResult<Vec<crate::models::MockInterviewSession>> {
                Ok(vec![])
            }
        }
        struct NoopMockInterviewer;
        #[async_trait::async_trait]
        impl MockInterviewer for NoopMockInterviewer {
            async fn generate_opening_question(
                &self,
                _t: &str,
                _r: &str,
                _e: &str,
                _d: &str,
                _c: Option<&str>,
                _s: &[String],
                _w: &[String],
            ) -> AppResult<String> {
                Err(crate::errors::AppError::Config(
                    "MockInterviewer not configured".to_string(),
                ))
            }
            async fn evaluate_turn(
                &self,
                _r: &str,
                _d: &str,
                _ts: &str,
                _q: &str,
                _a: &str,
                _f: bool,
            ) -> AppResult<(u8, String, Option<String>)> {
                Err(crate::errors::AppError::Config(
                    "MockInterviewer not configured".to_string(),
                ))
            }
            async fn generate_final_report(
                &self,
                _r: &str,
                _ts: &str,
                _fs: u8,
            ) -> AppResult<crate::models::InterviewReport> {
                Err(crate::errors::AppError::Config(
                    "MockInterviewer not configured".to_string(),
                ))
            }
        }
        let interview_service = Arc::new(InterviewService::new(
            Arc::new(NoopInterviewRepo),
            Arc::clone(&users),
            Arc::clone(&answers),
            Arc::new(NoopMockInterviewer),
        ));

        struct NoopResumeRepo;
        #[async_trait::async_trait]
        impl ResumeRepository for NoopResumeRepo {
            async fn save_resume(
                &self,
                r: crate::models::ResumeDocument,
            ) -> AppResult<crate::models::ResumeDocument> {
                Ok(r)
            }
            async fn find_resume_by_id(
                &self,
                _id: &str,
            ) -> AppResult<Option<crate::models::ResumeDocument>> {
                Ok(None)
            }
            async fn find_latest_resume_by_user(
                &self,
                _u: &str,
            ) -> AppResult<Option<crate::models::ResumeDocument>> {
                Ok(None)
            }
            async fn update_resume(
                &self,
                r: crate::models::ResumeDocument,
            ) -> AppResult<crate::models::ResumeDocument> {
                Ok(r)
            }
            async fn save_jd(
                &self,
                j: crate::models::JobDescriptionAnalysis,
            ) -> AppResult<crate::models::JobDescriptionAnalysis> {
                Ok(j)
            }
            async fn find_jd_by_id(
                &self,
                _id: &str,
            ) -> AppResult<Option<crate::models::JobDescriptionAnalysis>> {
                Ok(None)
            }
            async fn find_latest_jd_by_user(
                &self,
                _u: &str,
            ) -> AppResult<Option<crate::models::JobDescriptionAnalysis>> {
                Ok(None)
            }
            async fn save_report(
                &self,
                r: crate::models::ResumeReport,
            ) -> AppResult<crate::models::ResumeReport> {
                Ok(r)
            }
            async fn find_latest_report_by_user(
                &self,
                _u: &str,
            ) -> AppResult<Option<crate::models::ResumeReport>> {
                Ok(None)
            }
        }
        struct NoopResumeAnalyzer;
        #[async_trait::async_trait]
        impl ResumeAnalyzer for NoopResumeAnalyzer {
            async fn parse_resume(
                &self,
                _t: &str,
            ) -> AppResult<crate::ai::gemini::ParsedResumePayload> {
                unimplemented!()
            }
            async fn parse_jd(
                &self,
                _ti: &str,
                _c: Option<&str>,
                _r: &str,
            ) -> AppResult<crate::ai::gemini::ParsedJdPayload> {
                unimplemented!()
            }
            async fn compare_and_generate_report(
                &self,
                _r: &str,
                _j: Option<&str>,
                _f: Option<&str>,
            ) -> AppResult<crate::ai::gemini::ResumeComparisonPayload> {
                unimplemented!()
            }
        }
        let resume_service = Arc::new(ResumeService::new(
            Arc::new(NoopResumeRepo),
            Arc::new(NoopResumeAnalyzer),
            std::env::temp_dir().join("interviewiq_test_resumes"),
        ));

        struct NoopAtsRepo;
        #[async_trait::async_trait]
        impl AtsRepository for NoopAtsRepo {
            async fn save_resume(&self, r: crate::models::AtsResume) -> AppResult<crate::models::AtsResume> {
                Ok(r)
            }
            async fn find_resume_by_id(&self, _id: &str) -> AppResult<Option<crate::models::AtsResume>> {
                Ok(None)
            }
            async fn update_resume(&self, r: crate::models::AtsResume) -> AppResult<crate::models::AtsResume> {
                Ok(r)
            }
            async fn list_resumes_by_user(&self, _u: &mongodb::bson::oid::ObjectId) -> AppResult<Vec<crate::models::AtsResume>> {
                Ok(vec![])
            }
            async fn delete_expired_temp_resumes(&self) -> AppResult<Vec<String>> {
                Ok(vec![])
            }
            async fn save_session(&self, s: crate::models::ResumeAnalysisSession) -> AppResult<crate::models::ResumeAnalysisSession> {
                Ok(s)
            }
            async fn find_session_by_hash(&self, _h: &str) -> AppResult<Option<crate::models::ResumeAnalysisSession>> {
                Ok(None)
            }
            async fn update_session(&self, _s: crate::models::ResumeAnalysisSession) -> AppResult<()> {
                Ok(())
            }
            async fn save_jd(&self, j: crate::models::AtsJobDescription) -> AppResult<crate::models::AtsJobDescription> {
                Ok(j)
            }
            async fn claim_jd(&self, _j: &mongodb::bson::oid::ObjectId, _u: &mongodb::bson::oid::ObjectId) -> AppResult<()> {
                Ok(())
            }
            async fn find_report_by_content_hash(&self, _r: &mongodb::bson::oid::ObjectId, _h: &str) -> AppResult<Option<crate::models::AtsReport>> {
                Ok(None)
            }
            async fn save_report(&self, r: crate::models::AtsReport) -> AppResult<crate::models::AtsReport> {
                Ok(r)
            }
            async fn find_report_by_id(&self, _id: &str) -> AppResult<Option<crate::models::AtsReport>> {
                Ok(None)
            }
            async fn find_latest_report_by_resume(&self, _r: &mongodb::bson::oid::ObjectId) -> AppResult<Option<crate::models::AtsReport>> {
                Ok(None)
            }
            async fn claim_report(&self, _r: &mongodb::bson::oid::ObjectId, _u: &mongodb::bson::oid::ObjectId) -> AppResult<()> {
                Ok(())
            }
            async fn find_profile_by_user(&self, _u: &mongodb::bson::oid::ObjectId) -> AppResult<Option<crate::models::CandidateProfile>> {
                Ok(None)
            }
            async fn upsert_profile(&self, p: crate::models::CandidateProfile) -> AppResult<crate::models::CandidateProfile> {
                Ok(p)
            }
        }
        struct NoopAtsAi;
        #[async_trait::async_trait]
        impl AtsAiEngine for NoopAtsAi {
            async fn parse_structured_resume(&self, _t: &str) -> AppResult<crate::ai::gemini::StructuredResumeParsePayload> {
                unimplemented!()
            }
            async fn analyze_general_ats(&self, _t: &str) -> AppResult<crate::ai::gemini::RawAtsAnalysisPayload> {
                unimplemented!()
            }
            async fn analyze_job_specific_ats(&self, _t: &str, _j: &str) -> AppResult<crate::ai::gemini::RawAtsAnalysisPayload> {
                unimplemented!()
            }
        }
        let ats_service = Arc::new(AtsService::new(
            Arc::new(NoopAtsRepo),
            users,
            Arc::new(NoopAtsAi),
            Arc::clone(&settings_arc),
            std::env::temp_dir().join("interviewiq_test_resumes"),
        ));

        struct NoopAnalyticsRepo;
        #[async_trait::async_trait]
        impl AnalyticsRepository for NoopAnalyticsRepo {
            async fn aggregate_user_metrics(
                &self,
                _u: &str,
            ) -> AppResult<crate::repositories::AggregatedUserMetrics> {
                unimplemented!()
            }
        }
        struct NoopAdvisor;
        #[async_trait::async_trait]
        impl AnalyticsAdvisor for NoopAdvisor {
            async fn generate_recommendations(
                &self,
                _s: &str,
                _c: f64,
                _m: f64,
                _l: u32,
            ) -> AppResult<crate::ai::gemini::AnalyticsAdvicePayload> {
                Err(crate::errors::AppError::Config(
                    "Advisor not configured".to_string(),
                ))
            }
        }
        let analytics_service = Arc::new(AnalyticsService::new(
            Arc::new(NoopAnalyticsRepo),
            Arc::new(NoopAdvisor),
        ));

        let rate_limiter = Arc::new(RateLimiter::new(None));

        Self {
            settings: settings_arc,
            mongo: None,
            redis: None,
            http_client: reqwest::Client::new(),
            auth_service,
            question_service,
            answer_service,
            learning_service,
            coding_service,
            interview_service,
            resume_service,
            ats_service,
            analytics_service,
            signaling_hub: SignalingHub::default(),
            rate_limiter,
            started_at: Utc::now(),
        }
    }

    /// Construct `AppState` with custom answer evaluation dependencies (for answer tests).
    pub fn for_tests_with_answers(
        settings: Settings,
        users: Arc<dyn UserRepository>,
        tokens: Arc<dyn TokenRepository>,
        questions: Arc<dyn QuestionRepository>,
        generator: Arc<dyn QuestionGenerator>,
        answers: Arc<dyn AnswerRepository>,
        evaluator: Arc<dyn AnswerEvaluator>,
    ) -> Self {
        struct NoopLearningRepo;
        #[async_trait::async_trait]
        impl LearningRepository for NoopLearningRepo {
            async fn find_plan_for_date(
                &self,
                _u: &str,
                _d: &str,
                _l: crate::models::LearningLevel,
            ) -> AppResult<Option<crate::models::LearningPlan>> {
                Ok(None)
            }
            async fn find_latest_plan_for_date(
                &self,
                _u: &str,
                _d: &str,
            ) -> AppResult<Option<crate::models::LearningPlan>> {
                Ok(None)
            }
            async fn find_plan_by_id(
                &self,
                _id: &str,
            ) -> AppResult<Option<crate::models::LearningPlan>> {
                Ok(None)
            }
            async fn upsert_plan(
                &self,
                p: crate::models::LearningPlan,
            ) -> AppResult<crate::models::LearningPlan> {
                Ok(p)
            }
            async fn list_plans_since(
                &self,
                _u: &str,
                _s: &str,
            ) -> AppResult<Vec<crate::models::LearningPlan>> {
                Ok(vec![])
            }
            async fn get_or_init_progress(
                &self,
                _u: &str,
            ) -> AppResult<crate::models::LearningProgress> {
                unimplemented!()
            }
            async fn save_progress(
                &self,
                p: crate::models::LearningProgress,
            ) -> AppResult<crate::models::LearningProgress> {
                Ok(p)
            }
        }

        struct NoopPlanGenerator;
        #[async_trait::async_trait]
        impl LearningPlanGenerator for NoopPlanGenerator {
            async fn generate_daily_plan(
                &self,
                _l: crate::models::LearningLevel,
                _r: Option<&str>,
                _s: &[String],
                _w: &[String],
                _f: Option<&str>,
            ) -> AppResult<crate::ai::gemini::GeneratedLearningPlanPayload> {
                Err(crate::errors::AppError::Config(
                    "LearningPlanGenerator not configured".to_string(),
                ))
            }
        }

        Self::for_tests_with_learning(
            settings,
            users,
            tokens,
            questions,
            generator,
            answers,
            evaluator,
            Arc::new(NoopLearningRepo),
            Arc::new(NoopPlanGenerator),
        )
    }

    /// Construct `AppState` with custom repository/generator implementations (for tests).
    pub fn for_tests_with_questions(
        settings: Settings,
        users: Arc<dyn UserRepository>,
        tokens: Arc<dyn TokenRepository>,
        questions: Arc<dyn QuestionRepository>,
        generator: Arc<dyn QuestionGenerator>,
    ) -> Self {
        struct NoopAnswerRepo;
        #[async_trait::async_trait]
        impl AnswerRepository for NoopAnswerRepo {
            async fn create(
                &self,
                a: crate::models::AnswerEvaluation,
            ) -> AppResult<crate::models::AnswerEvaluation> {
                Ok(a)
            }
            async fn find_by_id(
                &self,
                _id: &str,
            ) -> AppResult<Option<crate::models::AnswerEvaluation>> {
                Ok(None)
            }
            async fn list_by_user(
                &self,
                _uid: &str,
                _topic: Option<&str>,
                _page: u64,
                _limit: u64,
            ) -> AppResult<(Vec<crate::models::AnswerEvaluation>, u64)> {
                Ok((vec![], 0))
            }
            async fn list_all_by_user(
                &self,
                _uid: &str,
            ) -> AppResult<Vec<crate::models::AnswerEvaluation>> {
                Ok(vec![])
            }
        }

        struct NoopEvaluator;
        #[async_trait::async_trait]
        impl AnswerEvaluator for NoopEvaluator {
            async fn evaluate_answer(
                &self,
                _topic: &str,
                _q: &str,
                _a: &str,
                _w: &[String],
                _m: Option<&str>,
            ) -> AppResult<crate::ai::evaluators::RawAnswerEvaluationPayload> {
                Err(crate::errors::AppError::Config(
                    "AnswerEvaluator not configured".to_string(),
                ))
            }
        }

        Self::for_tests_with_answers(
            settings,
            users,
            tokens,
            questions,
            generator,
            Arc::new(NoopAnswerRepo),
            Arc::new(NoopEvaluator),
        )
    }

    /// Construct `AppState` with custom auth repositories (for auth tests).
    pub fn for_tests(
        settings: Settings,
        users: Arc<dyn UserRepository>,
        tokens: Arc<dyn TokenRepository>,
    ) -> Self {
        struct NoopGenerator;
        #[async_trait::async_trait]
        impl QuestionGenerator for NoopGenerator {
            async fn generate_question(
                &self,
                _topic: &str,
                _subtopic: &str,
                _difficulty: crate::models::Difficulty,
                _focus: Option<&str>,
            ) -> AppResult<crate::ai::gemini::GeneratedQuestionPayload> {
                Err(crate::errors::AppError::Config(
                    "QuestionGenerator not configured in auth test".to_string(),
                ))
            }
        }

        struct NoopQuestionRepo;
        #[async_trait::async_trait]
        impl QuestionRepository for NoopQuestionRepo {
            async fn create(&self, q: crate::models::Question) -> AppResult<crate::models::Question> {
                Ok(q)
            }
            async fn find_by_id(&self, _id: &str) -> AppResult<Option<crate::models::Question>> {
                Ok(None)
            }
            async fn list(
                &self,
                _filter: crate::repositories::QuestionFilter,
                _page: u64,
                _limit: u64,
            ) -> AppResult<(Vec<crate::models::Question>, u64)> {
                Ok((vec![], 0))
            }
            async fn toggle_bookmark(
                &self,
                _uid: &str,
                _qid: &str,
            ) -> AppResult<crate::models::UserQuestionProgress> {
                unimplemented!()
            }
            async fn toggle_completed(
                &self,
                _uid: &str,
                _qid: &str,
            ) -> AppResult<crate::models::UserQuestionProgress> {
                unimplemented!()
            }
            async fn get_user_progress_map(
                &self,
                _uid: &str,
                _qids: &[String],
            ) -> AppResult<std::collections::HashMap<String, crate::models::UserQuestionProgress>>
            {
                Ok(Default::default())
            }
            async fn get_all_user_progress(
                &self,
                _uid: &str,
            ) -> AppResult<Vec<crate::models::UserQuestionProgress>> {
                Ok(vec![])
            }
            async fn list_all_visible(
                &self,
                _uid: Option<&str>,
            ) -> AppResult<Vec<crate::models::Question>> {
                Ok(vec![])
            }
        }

        Self::for_tests_with_questions(
            settings,
            users,
            tokens,
            Arc::new(NoopQuestionRepo),
            Arc::new(NoopGenerator),
        )
    }
}
