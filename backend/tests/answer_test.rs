use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use mongodb::bson::oid::ObjectId;
use serde_json::{json, Value};
use tokio::sync::Mutex;
use tower::ServiceExt;

use interviewiq_backend::{
    ai::{
        evaluators::{
            validate_ai_evaluation, AnswerEvaluator, RawAnswerEvaluationPayload, RawCriterionScores,
        },
        gemini::{GeneratedQuestionPayload, QuestionGenerator},
    },
    build_app,
    config::Settings,
    errors::AppResult,
    models::{
        ActionTokenPurpose, ActionTokenRecord, AnswerEvaluation, Difficulty, Question,
        RefreshTokenRecord, User, UserQuestionProgress, UserRole,
    },
    repositories::{
        AnswerRepository, QuestionFilter, QuestionRepository, TokenRepository, UserRepository,
    },
    schemas::user::UpdateProfileRequest,
    state::AppState,
};

#[derive(Default)]
struct DummyUserRepo;
#[async_trait]
impl UserRepository for DummyUserRepo {
    async fn create(&self, u: User) -> AppResult<User> {
        Ok(u)
    }
    async fn find_by_email(&self, _e: &str) -> AppResult<Option<User>> {
        Ok(None)
    }
    async fn find_by_id(&self, _id: &str) -> AppResult<Option<User>> {
        Ok(None)
    }
    async fn update_profile(&self, _id: &str, _r: UpdateProfileRequest) -> AppResult<User> {
        unimplemented!()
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

#[derive(Default)]
struct DummyQuestionRepo;
#[async_trait]
impl QuestionRepository for DummyQuestionRepo {
    async fn create(&self, q: Question) -> AppResult<Question> {
        Ok(q)
    }
    async fn find_by_id(&self, _id: &str) -> AppResult<Option<Question>> {
        Ok(None)
    }
    async fn list(
        &self,
        _f: QuestionFilter,
        _p: u64,
        _l: u64,
    ) -> AppResult<(Vec<Question>, u64)> {
        Ok((vec![], 0))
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
        Ok(vec![])
    }
}

struct DummyGenerator;
#[async_trait]
impl QuestionGenerator for DummyGenerator {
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

#[derive(Default)]
struct InMemoryAnswerRepo {
    items: Mutex<Vec<AnswerEvaluation>>,
}

#[async_trait]
impl AnswerRepository for InMemoryAnswerRepo {
    async fn create(&self, mut evaluation: AnswerEvaluation) -> AppResult<AnswerEvaluation> {
        if evaluation.id.is_none() {
            evaluation.id = Some(ObjectId::new());
        }
        let mut items = self.items.lock().await;
        items.push(evaluation.clone());
        Ok(evaluation)
    }

    async fn find_by_id(&self, id: &str) -> AppResult<Option<AnswerEvaluation>> {
        let items = self.items.lock().await;
        Ok(items
            .iter()
            .find(|e| e.id_hex().as_deref() == Some(id))
            .cloned())
    }

    async fn list_by_user(
        &self,
        user_id: &str,
        topic: Option<&str>,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<AnswerEvaluation>, u64)> {
        let items = self.items.lock().await;
        let filtered: Vec<AnswerEvaluation> = items
            .iter()
            .rev()
            .filter(|e| {
                e.user_id == user_id && topic.map(|t| e.topic == t).unwrap_or(true)
            })
            .cloned()
            .collect();

        let total = filtered.len() as u64;
        let start = ((page.saturating_sub(1)) * limit) as usize;
        let paged = filtered
            .into_iter()
            .skip(start)
            .take(limit as usize)
            .collect();
        Ok((paged, total))
    }

    async fn list_all_by_user(&self, user_id: &str) -> AppResult<Vec<AnswerEvaluation>> {
        let items = self.items.lock().await;
        Ok(items
            .iter()
            .filter(|e| e.user_id == user_id)
            .cloned()
            .collect())
    }
}

struct SequenceMockEvaluator {
    call_count: Mutex<usize>,
}

impl SequenceMockEvaluator {
    fn new() -> Self {
        Self {
            call_count: Mutex::new(0),
        }
    }
}

#[async_trait]
impl AnswerEvaluator for SequenceMockEvaluator {
    async fn evaluate_answer(
        &self,
        _topic: &str,
        _question: &str,
        _user_answer: &str,
        _recent_weaknesses: &[String],
        _model_override: Option<&str>,
    ) -> AppResult<RawAnswerEvaluationPayload> {
        let mut count = self.call_count.lock().await;
        *count += 1;

        if *count == 1 {
            // First attempt: weaker score
            Ok(RawAnswerEvaluationPayload {
                overall_score: Some(99.0), // Intentionally inflated to verify server recomputation
                criterion_scores: RawCriterionScores {
                    technical_accuracy: 55.0,
                    conceptual_understanding: 50.0,
                    explanation_clarity: 50.0,
                    completeness: 45.0,
                    real_world_relevance: 50.0,
                    interview_communication_quality: 55.0,
                },
                correctness_analysis: "Partially correct, missed microtask queue ordering."
                    .to_string(),
                missing_concepts: vec!["Microtask queue".to_string()],
                incorrect_statements: vec!["setTimeout runs before Promises".to_string()],
                improved_interview_ready_answer:
                    "Microtasks run before macrotasks after the call stack clears.".to_string(),
                simple_explanation: "Promises go to the VIP microtask line.".to_string(),
                real_world_example: "React state batching and fetch promise resolution."
                    .to_string(),
                code_example: Some("Promise.resolve().then(() => console.log(1));".to_string()),
                follow_up_questions: vec!["How does Node.js process.nextTick differ?".to_string()],
                recommended_topics: vec!["Event Loop".to_string()],
                communication_issues: vec!["Did not structure answer with an example".to_string()],
            })
        } else {
            // Second attempt: stronger score showing improvement
            Ok(RawAnswerEvaluationPayload {
                overall_score: Some(85.0),
                criterion_scores: RawCriterionScores {
                    technical_accuracy: 85.0,
                    conceptual_understanding: 85.0,
                    explanation_clarity: 80.0,
                    completeness: 80.0,
                    real_world_relevance: 85.0,
                    interview_communication_quality: 85.0,
                },
                correctness_analysis: "Accurate explanation of microtasks and macrotasks."
                    .to_string(),
                missing_concepts: vec![],
                incorrect_statements: vec!["setTimeout runs before Promises".to_string()],
                improved_interview_ready_answer: "Clear and well-structured response.".to_string(),
                simple_explanation: "Call stack -> microtasks -> next macrotask.".to_string(),
                real_world_example: "Preventing UI jank during async updates.".to_string(),
                code_example: None,
                follow_up_questions: vec!["What about requestAnimationFrame?".to_string()],
                recommended_topics: vec!["Event Loop".to_string()],
                communication_issues: vec![],
            })
        }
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
        jwt_secret: "test_secret_key_for_interviewiq_answer_tests".to_string(),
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

fn test_app() -> (axum::Router, AppState) {
    let state = AppState::for_tests_with_answers(
        test_settings(),
        Arc::new(DummyUserRepo),
        Arc::new(DummyTokenRepo),
        Arc::new(DummyQuestionRepo),
        Arc::new(DummyGenerator),
        Arc::new(InMemoryAnswerRepo::default()),
        Arc::new(SequenceMockEvaluator::new()),
    );
    let app = build_app(state.clone());
    (app, state)
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn unit_validate_ai_evaluation_rejects_invalid_and_recomputes_score() {
    let invalid = RawAnswerEvaluationPayload {
        overall_score: Some(80.0),
        criterion_scores: RawCriterionScores {
            technical_accuracy: 150.0, // Out of range
            conceptual_understanding: 80.0,
            explanation_clarity: 80.0,
            completeness: 80.0,
            real_world_relevance: 80.0,
            interview_communication_quality: 80.0,
        },
        correctness_analysis: "Ok".to_string(),
        missing_concepts: vec![],
        incorrect_statements: vec![],
        improved_interview_ready_answer: "Better".to_string(),
        simple_explanation: "Simple".to_string(),
        real_world_example: "Example".to_string(),
        code_example: None,
        follow_up_questions: vec![],
        recommended_topics: vec![],
        communication_issues: vec![],
    };
    assert!(validate_ai_evaluation(invalid).is_err());

    let valid = RawAnswerEvaluationPayload {
        overall_score: Some(99.0), // Bogus AI overall score
        criterion_scores: RawCriterionScores {
            technical_accuracy: 60.0,
            conceptual_understanding: 60.0,
            explanation_clarity: 60.0,
            completeness: 60.0,
            real_world_relevance: 60.0,
            interview_communication_quality: 60.0,
        },
        correctness_analysis: "Solid".to_string(),
        missing_concepts: vec![],
        incorrect_statements: vec![],
        improved_interview_ready_answer: "Improved".to_string(),
        simple_explanation: "Simple".to_string(),
        real_world_example: "Real".to_string(),
        code_example: None,
        follow_up_questions: vec![],
        recommended_topics: vec![],
        communication_issues: vec![],
    };
    let validated = validate_ai_evaluation(valid).unwrap();
    assert_eq!(validated.overall_score, 60);
}

#[tokio::test]
async fn test_evaluate_history_weaknesses_and_improvement() {
    let (app, state) = test_app();
    let token = state
        .auth_service
        .jwt_service()
        .sign_access_token("user-1", "u1@example.com", UserRole::Candidate)
        .unwrap();

    // 1. Evaluate first answer (server recomputes score to 51, not 99)
    let eval1_req = Request::builder()
        .method("POST")
        .uri("/api/answers/evaluate")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "topic": "JavaScript",
                "question_text": "Explain how the JavaScript Event Loop prioritizes tasks.",
                "user_answer": "The event loop runs setTimeout callbacks before promises.",
                "model": "gemini-2.5-flash"
            })
            .to_string(),
        ))
        .unwrap();
    let eval1_res = app.clone().oneshot(eval1_req).await.unwrap();
    assert_eq!(eval1_res.status(), StatusCode::CREATED);
    let eval1_json = json_body(eval1_res).await;
    assert_eq!(eval1_json["overall_score"], 51);
    assert_eq!(eval1_json["model_used"], "gemini-2.5-flash");
    let eval1_id = eval1_json["id"].as_str().unwrap().to_string();

    // 2. Unsupported model is rejected
    let bad_model_req = Request::builder()
        .method("POST")
        .uri("/api/answers/evaluate")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "topic": "JavaScript",
                "question_text": "Explain how the JavaScript Event Loop prioritizes tasks.",
                "user_answer": "This is a sufficiently long test answer for validation.",
                "model": "unknown-model-xyz"
            })
            .to_string(),
        ))
        .unwrap();
    let bad_model_res = app.clone().oneshot(bad_model_req).await.unwrap();
    assert_eq!(bad_model_res.status(), StatusCode::BAD_REQUEST);

    // 3. Evaluate second answer (higher score)
    let eval2_req = Request::builder()
        .method("POST")
        .uri("/api/answers/evaluate")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "topic": "JavaScript",
                "question_text": "Explain how the JavaScript Event Loop prioritizes tasks.",
                "user_answer": "After the call stack clears, the event loop drains the microtask queue before picking the next macrotask."
            })
            .to_string(),
        ))
        .unwrap();
    let eval2_res = app.clone().oneshot(eval2_req).await.unwrap();
    assert_eq!(eval2_res.status(), StatusCode::CREATED);
    let eval2_json = json_body(eval2_res).await;
    assert_eq!(eval2_json["overall_score"], 84);

    // 4. History endpoint
    let hist_req = Request::builder()
        .method("GET")
        .uri("/api/answers/history?page=1&limit=10")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let hist_res = app.clone().oneshot(hist_req).await.unwrap();
    assert_eq!(hist_res.status(), StatusCode::OK);
    assert_eq!(json_body(hist_res).await["total"], 2);

    // 5. Get by ID (owner succeeds, other user gets 403)
    let other_token = state
        .auth_service
        .jwt_service()
        .sign_access_token("user-2", "u2@example.com", UserRole::Candidate)
        .unwrap();
    let forbidden_req = Request::builder()
        .method("GET")
        .uri(format!("/api/answers/{eval1_id}"))
        .header(header::AUTHORIZATION, format!("Bearer {other_token}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(forbidden_req).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );

    // 6. Weaknesses endpoint detects repeated mistake
    let weak_req = Request::builder()
        .method("GET")
        .uri("/api/answers/weaknesses")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let weak_res = app.clone().oneshot(weak_req).await.unwrap();
    assert_eq!(weak_res.status(), StatusCode::OK);
    let weak_json = json_body(weak_res).await;
    assert_eq!(weak_json["repeated_mistakes"][0]["count"], 2);
    assert!(!weak_json["communication_problems"].as_array().unwrap().is_empty());

    // 7. Improvement endpoint detects positive trend
    let imp_req = Request::builder()
        .method("GET")
        .uri("/api/answers/improvement")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let imp_res = app.oneshot(imp_req).await.unwrap();
    assert_eq!(imp_res.status(), StatusCode::OK);
    let imp_json = json_body(imp_res).await;
    assert_eq!(imp_json["trend_direction"], "improving");
    assert_eq!(imp_json["latest_score"], 84);
}
