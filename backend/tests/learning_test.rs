use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use chrono::{NaiveDate, Utc};
use http_body_util::BodyExt;
use mongodb::bson::oid::ObjectId;
use serde_json::{json, Value};
use tokio::sync::Mutex;
use tower::ServiceExt;

use interviewiq_backend::{
    ai::{
        evaluators::{AnswerEvaluator, RawAnswerEvaluationPayload},
        gemini::{
            GeneratedLearningPlanPayload, GeneratedQuestionPayload, GeneratedStudyTaskPayload,
            LearningPlanGenerator, QuestionGenerator,
        },
    },
    build_app,
    config::Settings,
    errors::AppResult,
    models::{
        ActionTokenPurpose, ActionTokenRecord, AnswerEvaluation, CriterionScores, Difficulty,
        LearningLevel, LearningPlan, LearningProgress, Question, RefreshTokenRecord, StudyTaskType,
        User, UserQuestionProgress, UserRole,
    },
    repositories::{
        AnswerRepository, LearningRepository, QuestionFilter, QuestionRepository, TokenRepository,
        UserRepository,
    },
    schemas::user::UpdateProfileRequest,
    state::AppState,
};

struct StaticUserRepo {
    user: User,
}

#[async_trait]
impl UserRepository for StaticUserRepo {
    async fn create(&self, u: User) -> AppResult<User> {
        Ok(u)
    }
    async fn find_by_email(&self, _e: &str) -> AppResult<Option<User>> {
        Ok(Some(self.user.clone()))
    }
    async fn find_by_id(&self, id: &str) -> AppResult<Option<User>> {
        if self.user.id_hex().as_deref() == Some(id) {
            Ok(Some(self.user.clone()))
        } else {
            Ok(None)
        }
    }
    async fn update_profile(&self, _id: &str, _r: UpdateProfileRequest) -> AppResult<User> {
        Ok(self.user.clone())
    }
    async fn update_password(&self, _id: &str, _h: &str) -> AppResult<()> {
        Ok(())
    }
    async fn mark_verified(&self, _id: &str) -> AppResult<()> {
        Ok(())
    }
}

#[derive(Default)]
struct DummyTokenRepo;
#[async_trait]
impl TokenRepository for DummyTokenRepo {
    async fn store_refresh_token(&self, _r: RefreshTokenRecord) -> AppResult<()> {
        Ok(())
    }
    async fn find_active_refresh_token(&self, _h: &str) -> AppResult<Option<RefreshTokenRecord>> {
        Ok(None)
    }
    async fn revoke_refresh_token(&self, _h: &str) -> AppResult<()> {
        Ok(())
    }
    async fn revoke_all_user_refresh_tokens(&self, _u: &str) -> AppResult<()> {
        Ok(())
    }
    async fn store_action_token(&self, _r: ActionTokenRecord) -> AppResult<()> {
        Ok(())
    }
    async fn consume_action_token(
        &self,
        _h: &str,
        _p: ActionTokenPurpose,
    ) -> AppResult<Option<ActionTokenRecord>> {
        Ok(None)
    }
}

struct SeededQuestionRepo {
    questions: Vec<Question>,
}

#[async_trait]
impl QuestionRepository for SeededQuestionRepo {
    async fn create(&self, q: Question) -> AppResult<Question> {
        Ok(q)
    }
    async fn find_by_id(&self, _id: &str) -> AppResult<Option<Question>> {
        Ok(None)
    }
    async fn list(
        &self,
        filter: QuestionFilter,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<Question>, u64)> {
        let filtered: Vec<Question> = self
            .questions
            .iter()
            .filter(|q| {
                filter
                    .topic
                    .as_ref()
                    .map(|t| q.topic.eq_ignore_ascii_case(t))
                    .unwrap_or(true)
            })
            .cloned()
            .collect();
        let total = filtered.len() as u64;
        let start = ((page.saturating_sub(1)) * limit) as usize;
        Ok((filtered.into_iter().skip(start).take(limit as usize).collect(), total))
    }
    async fn toggle_bookmark(&self, _u: &str, _q: &str) -> AppResult<UserQuestionProgress> {
        unimplemented!()
    }
    async fn toggle_completed(&self, _u: &str, _q: &str) -> AppResult<UserQuestionProgress> {
        unimplemented!()
    }
    async fn get_user_progress_map(
        &self,
        _u: &str,
        _q: &[String],
    ) -> AppResult<HashMap<String, UserQuestionProgress>> {
        Ok(Default::default())
    }
    async fn get_all_user_progress(&self, _u: &str) -> AppResult<Vec<UserQuestionProgress>> {
        Ok(vec![])
    }
    async fn list_all_visible(&self, _u: Option<&str>) -> AppResult<Vec<Question>> {
        Ok(self.questions.clone())
    }
}

struct SeededAnswerRepo {
    evals: Vec<AnswerEvaluation>,
}

#[async_trait]
impl AnswerRepository for SeededAnswerRepo {
    async fn create(&self, e: AnswerEvaluation) -> AppResult<AnswerEvaluation> {
        Ok(e)
    }
    async fn find_by_id(&self, _id: &str) -> AppResult<Option<AnswerEvaluation>> {
        Ok(None)
    }
    async fn list_by_user(
        &self,
        _u: &str,
        _t: Option<&str>,
        _p: u64,
        _l: u64,
    ) -> AppResult<(Vec<AnswerEvaluation>, u64)> {
        Ok((self.evals.clone(), self.evals.len() as u64))
    }
    async fn list_all_by_user(&self, _u: &str) -> AppResult<Vec<AnswerEvaluation>> {
        Ok(self.evals.clone())
    }
}

#[derive(Default)]
struct InMemoryLearningRepo {
    plans: Mutex<Vec<LearningPlan>>,
    progress: Mutex<HashMap<String, LearningProgress>>,
}

#[async_trait]
impl LearningRepository for InMemoryLearningRepo {
    async fn find_plan_for_date(
        &self,
        user_id: &str,
        plan_date: &str,
        level: LearningLevel,
    ) -> AppResult<Option<LearningPlan>> {
        let plans = self.plans.lock().await;
        Ok(plans
            .iter()
            .find(|p| p.user_id == user_id && p.plan_date == plan_date && p.level == level)
            .cloned())
    }

    async fn find_latest_plan_for_date(
        &self,
        user_id: &str,
        plan_date: &str,
    ) -> AppResult<Option<LearningPlan>> {
        let plans = self.plans.lock().await;
        Ok(plans
            .iter()
            .rev()
            .find(|p| p.user_id == user_id && p.plan_date == plan_date)
            .cloned())
    }

    async fn find_plan_by_id(&self, id: &str) -> AppResult<Option<LearningPlan>> {
        let plans = self.plans.lock().await;
        Ok(plans
            .iter()
            .find(|p| p.id_hex().as_deref() == Some(id))
            .cloned())
    }

    async fn upsert_plan(&self, mut plan: LearningPlan) -> AppResult<LearningPlan> {
        let mut plans = self.plans.lock().await;
        if let Some(existing) = plans.iter_mut().find(|p| {
            p.user_id == plan.user_id && p.plan_date == plan.plan_date && p.level == plan.level
        }) {
            plan.id = existing.id;
            *existing = plan.clone();
            return Ok(plan);
        }
        plan.id = Some(ObjectId::new());
        plans.push(plan.clone());
        Ok(plan)
    }

    async fn list_plans_since(
        &self,
        user_id: &str,
        since_date: &str,
    ) -> AppResult<Vec<LearningPlan>> {
        let plans = self.plans.lock().await;
        Ok(plans
            .iter()
            .filter(|p| p.user_id == user_id && p.plan_date.as_str() >= since_date)
            .cloned()
            .collect())
    }

    async fn get_or_init_progress(&self, user_id: &str) -> AppResult<LearningProgress> {
        let mut map = self.progress.lock().await;
        Ok(map
            .entry(user_id.to_string())
            .or_insert_with(|| LearningProgress {
                id: Some(ObjectId::new()),
                user_id: user_id.to_string(),
                current_streak_days: 0,
                longest_streak_days: 0,
                last_active_date: None,
                completed_topics: vec![],
                total_tasks_completed: 0,
                updated_at: Utc::now(),
            })
            .clone())
    }

    async fn save_progress(&self, progress: LearningProgress) -> AppResult<LearningProgress> {
        let mut map = self.progress.lock().await;
        map.insert(progress.user_id.clone(), progress.clone());
        Ok(progress)
    }
}

struct CountingPlanGenerator {
    calls: Arc<Mutex<usize>>,
}

#[async_trait]
impl LearningPlanGenerator for CountingPlanGenerator {
    async fn generate_daily_plan(
        &self,
        _level: LearningLevel,
        _target_role: Option<&str>,
        _skills: &[String],
        _weak_topics: &[String],
        _focus_topic: Option<&str>,
    ) -> AppResult<GeneratedLearningPlanPayload> {
        let mut c = self.calls.lock().await;
        *c += 1;

        Ok(GeneratedLearningPlanPayload {
            focus_topics: vec!["JavaScript".to_string()],
            revision_reminders: vec!["Review lexical scope".to_string()],
            tasks: vec![
                GeneratedStudyTaskPayload {
                    title: "Closure fundamentals".to_string(),
                    topic: "JavaScript".to_string(),
                    subtopic: "Closures".to_string(),
                    task_type: StudyTaskType::Concept,
                    description: "Review how lexical environments persist.".to_string(),
                    estimated_minutes: 20,
                },
                GeneratedStudyTaskPayload {
                    title: "Closure coding exercise".to_string(),
                    topic: "JavaScript".to_string(),
                    subtopic: "Closures".to_string(),
                    task_type: StudyTaskType::Coding,
                    description: "Implement a memoize() helper using closures.".to_string(),
                    estimated_minutes: 25,
                },
            ],
        })
    }
}

struct DummyQGen;
#[async_trait]
impl QuestionGenerator for DummyQGen {
    async fn generate_question(
        &self,
        _t: &str,
        _s: &str,
        _d: Difficulty,
        _f: Option<&str>,
    ) -> AppResult<GeneratedQuestionPayload> {
        unimplemented!()
    }
}

struct DummyEval;
#[async_trait]
impl AnswerEvaluator for DummyEval {
    async fn evaluate_answer(
        &self,
        _t: &str,
        _q: &str,
        _a: &str,
        _w: &[String],
        _m: Option<&str>,
    ) -> AppResult<RawAnswerEvaluationPayload> {
        unimplemented!()
    }
}

fn test_settings() -> Settings {
    Settings {
        app_name: "InterviewIQ-Test".to_string(),
        app_env: "development".to_string(),
        host: "127.0.0.1".to_string(),
        port: 0,
        cors_allowed_origins: vec!["http://localhost:3000".to_string()],
        mongodb_uri: "mongodb://localhost:27017".to_string(),
        mongodb_db_name: "interviewiq_test".to_string(),
        redis_url: "redis://localhost:6379".to_string(),
        gemini_api_key: String::new(),
        gemini_model: "gemini-2.0-flash".to_string(),
        jwt_secret: "test_secret_key_for_interviewiq_learning_tests".to_string(),
        jwt_access_expires_in_secs: 900,
        jwt_refresh_expires_in_secs: 604800,
        auth_rate_limit_max_requests: 100,
        auth_rate_limit_window_secs: 60,
        webrtc_stun_urls: vec!["stun:stun.l.google.com:19302".to_string()],
        webrtc_turn_url: None,
        webrtc_turn_username: None,
        webrtc_turn_credential: None,
    }
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn unit_streak_increments_and_resets_correctly() {
    let mut progress = LearningProgress {
        id: None,
        user_id: "u1".to_string(),
        current_streak_days: 0,
        longest_streak_days: 0,
        last_active_date: None,
        completed_topics: vec![],
        total_tasks_completed: 0,
        updated_at: Utc::now(),
    };

    let d1 = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let d2 = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
    let d5 = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();

    progress.record_activity(d1);
    assert_eq!(progress.current_streak_days, 1);
    progress.record_activity(d1); // same day
    assert_eq!(progress.current_streak_days, 1);
    progress.record_activity(d2); // consecutive day
    assert_eq!(progress.current_streak_days, 2);
    assert_eq!(progress.longest_streak_days, 2);
    progress.record_activity(d5); // gap resets streak
    assert_eq!(progress.current_streak_days, 1);
    assert_eq!(progress.longest_streak_days, 2);
}

#[tokio::test]
async fn test_learning_plan_deduplication_completion_and_weekly_report() {
    let user_oid = ObjectId::new();
    let user_id = user_oid.to_hex();
    let now = Utc::now();

    let user = User {
        id: Some(user_oid),
        name: "Dana".to_string(),
        email: "dana@example.com".to_string(),
        password_hash: "hash".to_string(),
        role: UserRole::Candidate,
        is_verified: true,
        experience: 3,
        target_role: Some("Senior Frontend Engineer".to_string()),
        skills: vec!["JavaScript".to_string(), "React".to_string()],
        created_at: now,
        updated_at: now,
    };

    let weak_eval = AnswerEvaluation {
        id: Some(ObjectId::new()),
        user_id: user_id.clone(),
        question_id: None,
        topic: "JavaScript".to_string(),
        question_text: "Explain closures".to_string(),
        user_answer: "Short answer".to_string(),
        model_used: "gemini-2.0-flash".to_string(),
        overall_score: 58,
        criterion_scores: CriterionScores {
            technical_accuracy: 60,
            conceptual_understanding: 55,
            explanation_clarity: 60,
            completeness: 55,
            real_world_relevance: 60,
            interview_communication_quality: 60,
        },
        correctness_analysis: "Needs more depth".to_string(),
        missing_concepts: vec!["Lexical environment".to_string()],
        incorrect_statements: vec![],
        improved_interview_ready_answer: "Improved".to_string(),
        simple_explanation: "Simple".to_string(),
        real_world_example: "Example".to_string(),
        code_example: None,
        follow_up_questions: vec![],
        recommended_topics: vec!["JavaScript".to_string()],
        communication_issues: vec![],
        created_at: now,
    };

    let seeded_q = Question {
        id: Some(ObjectId::new()),
        title: "Closures Deep Dive".to_string(),
        topic: "JavaScript".to_string(),
        subtopic: "Closures".to_string(),
        difficulty: Difficulty::Medium,
        question: "How do closures work?".to_string(),
        simple_explanation: "Simple".to_string(),
        interview_ready_answer: "Ready".to_string(),
        real_world_example: "Example".to_string(),
        code_example: "const fn = () => {};".to_string(),
        common_mistakes: vec![],
        follow_up_questions: vec![],
        tags: vec!["closures".to_string()],
        created_by: None,
        is_ai_generated: false,
        created_at: now,
        updated_at: now,
    };

    let gen_calls = Arc::new(Mutex::new(0usize));
    let state = AppState::for_tests_with_learning(
        test_settings(),
        Arc::new(StaticUserRepo { user }),
        Arc::new(DummyTokenRepo),
        Arc::new(SeededQuestionRepo {
            questions: vec![seeded_q],
        }),
        Arc::new(DummyQGen),
        Arc::new(SeededAnswerRepo {
            evals: vec![weak_eval],
        }),
        Arc::new(DummyEval),
        Arc::new(InMemoryLearningRepo::default()),
        Arc::new(CountingPlanGenerator {
            calls: Arc::clone(&gen_calls),
        }),
    );

    let app = build_app(state.clone());
    let token = state
        .auth_service
        .jwt_service()
        .sign_access_token(&user_id, "dana@example.com", UserRole::Candidate)
        .unwrap();

    // 1. First plan generation -> 201 Created, calls generator once
    let plan1_req = Request::builder()
        .method("POST")
        .uri("/api/learning/plan")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(json!({}).to_string()))
        .unwrap();
    let plan1_res = app.clone().oneshot(plan1_req).await.unwrap();
    assert_eq!(plan1_res.status(), StatusCode::CREATED);
    let plan1_json = json_body(plan1_res).await;
    assert_eq!(plan1_json["reused_existing"], false);
    assert_eq!(*gen_calls.lock().await, 1);
    let task_id = plan1_json["tasks"][0]["task_id"].as_str().unwrap().to_string();

    // 2. Second plan request on same day -> 200 OK, reused_existing: true, generator NOT called again
    let plan2_req = Request::builder()
        .method("POST")
        .uri("/api/learning/plan")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(json!({}).to_string()))
        .unwrap();
    let plan2_res = app.clone().oneshot(plan2_req).await.unwrap();
    assert_eq!(plan2_res.status(), StatusCode::OK);
    assert_eq!(json_body(plan2_res).await["reused_existing"], true);
    assert_eq!(*gen_calls.lock().await, 1);

    // 3. Recommendations include weak topic and seeded question
    let rec_req = Request::builder()
        .method("GET")
        .uri("/api/learning/recommendations")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let rec_res = app.clone().oneshot(rec_req).await.unwrap();
    assert_eq!(rec_res.status(), StatusCode::OK);
    let rec_json = json_body(rec_res).await;
    assert_eq!(rec_json["weak_topics"][0], "JavaScript");
    assert_eq!(rec_json["recommended_questions"].as_array().unwrap().len(), 1);

    // 4. Complete task and topic
    let comp_req = Request::builder()
        .method("POST")
        .uri("/api/learning/complete")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "task_id": task_id,
                "completed_topic": "JavaScript Closures"
            })
            .to_string(),
        ))
        .unwrap();
    let comp_res = app.clone().oneshot(comp_req).await.unwrap();
    assert_eq!(comp_res.status(), StatusCode::OK);
    let comp_json = json_body(comp_res).await;
    assert_eq!(comp_json["current_streak_days"], 1);
    assert_eq!(comp_json["total_tasks_completed"], 1);
    assert_eq!(comp_json["today_tasks_completed"], 1);
    assert_eq!(comp_json["today_tasks_total"], 2);

    // 5. Progress & Weekly Report
    let prog_req = Request::builder()
        .method("GET")
        .uri("/api/learning/progress")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(prog_req).await.unwrap().status(),
        StatusCode::OK
    );

    let report_req = Request::builder()
        .method("GET")
        .uri("/api/learning/weekly-report")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let report_res = app.oneshot(report_req).await.unwrap();
    assert_eq!(report_res.status(), StatusCode::OK);
    let report_json = json_body(report_res).await;
    assert_eq!(report_json["tasks_completed_this_week"], 1);
    assert_eq!(report_json["answers_evaluated_this_week"], 1);
    assert_eq!(report_json["average_score_this_week"], 58.0);
}
