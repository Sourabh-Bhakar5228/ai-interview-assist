use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use chrono::Utc;
use http_body_util::BodyExt;
use mongodb::bson::oid::ObjectId;
use serde_json::{json, Value};
use tokio::sync::Mutex;
use tower::ServiceExt;

use interviewiq_backend::{
    ai::gemini::MockInterviewer,
    build_app,
    config::Settings,
    errors::AppResult,
    models::{
        ActionTokenPurpose, ActionTokenRecord, AnswerEvaluation, InterviewReport,
        MockInterviewSession, RefreshTokenRecord, User, UserRole,
    },
    repositories::{AnswerRepository, InterviewRepository, TokenRepository, UserRepository},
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

#[derive(Default)]
struct DummyAnswerRepo;
#[async_trait]
impl AnswerRepository for DummyAnswerRepo {
    async fn create(&self, a: AnswerEvaluation) -> AppResult<AnswerEvaluation> {
        Ok(a)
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
        Ok((vec![], 0))
    }
    async fn list_all_by_user(&self, _u: &str) -> AppResult<Vec<AnswerEvaluation>> {
        Ok(vec![])
    }
}

#[derive(Default)]
struct InMemoryInterviewRepo {
    sessions: Mutex<Vec<MockInterviewSession>>,
}

#[async_trait]
impl InterviewRepository for InMemoryInterviewRepo {
    async fn create(&self, mut session: MockInterviewSession) -> AppResult<MockInterviewSession> {
        session.id = Some(ObjectId::new());
        let mut sessions = self.sessions.lock().await;
        sessions.push(session.clone());
        Ok(session)
    }

    async fn find_by_id(&self, id: &str) -> AppResult<Option<MockInterviewSession>> {
        let sessions = self.sessions.lock().await;
        Ok(sessions
            .iter()
            .find(|s| s.id_hex().as_deref() == Some(id))
            .cloned())
    }

    async fn update(&self, session: MockInterviewSession) -> AppResult<MockInterviewSession> {
        let mut sessions = self.sessions.lock().await;
        if let Some(existing) = sessions.iter_mut().find(|s| s.id == session.id) {
            *existing = session.clone();
        }
        Ok(session)
    }

    async fn list_by_user(
        &self,
        user_id: &str,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<MockInterviewSession>, u64)> {
        let sessions = self.sessions.lock().await;
        let filtered: Vec<MockInterviewSession> = sessions
            .iter()
            .rev()
            .filter(|s| s.user_id == user_id)
            .cloned()
            .collect();
        let total = filtered.len() as u64;
        let start = ((page.saturating_sub(1)) * limit) as usize;
        Ok((
            filtered.into_iter().skip(start).take(limit as usize).collect(),
            total,
        ))
    }

    async fn list_all_by_user(&self, user_id: &str) -> AppResult<Vec<MockInterviewSession>> {
        let sessions = self.sessions.lock().await;
        Ok(sessions
            .iter()
            .filter(|s| s.user_id == user_id)
            .cloned()
            .collect())
    }
}

struct MockAiInterviewer;

#[async_trait]
impl MockInterviewer for MockAiInterviewer {
    async fn generate_opening_question(
        &self,
        interview_type: &str,
        job_role: &str,
        _experience_level: &str,
        _difficulty: &str,
        _company: Option<&str>,
        _skills: &[String],
        _weak_areas: &[String],
    ) -> AppResult<String> {
        Ok(format!(
            "Welcome to your {interview_type} interview for {job_role}. How does React reconciliation work?"
        ))
    }

    async fn evaluate_turn(
        &self,
        _job_role: &str,
        _difficulty: &str,
        _transcript_summary: &str,
        _latest_question: &str,
        _latest_answer: &str,
        should_ask_follow_up: bool,
    ) -> AppResult<(u8, String, Option<String>)> {
        if should_ask_follow_up {
            Ok((
                80,
                "Good explanation of the virtual DOM diffing.".to_string(),
                Some("How do keys affect list reconciliation?".to_string()),
            ))
        } else {
            Ok((
                90,
                "Strong grasp of key stability and Fiber scheduling.".to_string(),
                None,
            ))
        }
    }

    async fn generate_final_report(
        &self,
        _job_role: &str,
        _transcript_summary: &str,
        final_score: u8,
    ) -> AppResult<InterviewReport> {
        Ok(InterviewReport {
            final_score,
            strengths: vec!["Clear architectural reasoning".to_string()],
            weaknesses: vec!["Could mention concurrent rendering edge cases".to_string()],
            recommended_revision_topics: vec!["React Fiber".to_string()],
            summary: "Strong performance overall.".to_string(),
        })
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
        jwt_secret: "test_secret_key_for_interviewiq_interview_tests".to_string(),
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

#[tokio::test]
async fn test_mock_interview_full_lifecycle_and_early_end() {
    let user_oid = ObjectId::new();
    let user_id = user_oid.to_hex();
    let now = Utc::now();

    let user = User {
        id: Some(user_oid),
        name: "Evan".to_string(),
        email: "evan@example.com".to_string(),
        password_hash: "hash".to_string(),
        role: UserRole::Candidate,
        is_verified: true,
        experience: 4,
        target_role: Some("Frontend Lead".to_string()),
        skills: vec!["React".to_string(), "TypeScript".to_string()],
        created_at: now,
        updated_at: now,
    };

    let state = AppState::for_tests_with_interviews(
        test_settings(),
        Arc::new(StaticUserRepo { user }),
        Arc::new(DummyTokenRepo),
        Arc::new(DummyAnswerRepo),
        Arc::new(InMemoryInterviewRepo::default()),
        Arc::new(MockAiInterviewer),
    );
    let app = build_app(state.clone());

    let token = state
        .auth_service
        .jwt_service()
        .sign_access_token(&user_id, "evan@example.com", UserRole::Candidate)
        .unwrap();

    // 1. Start interview with max_questions = 2
    let start_req = Request::builder()
        .method("POST")
        .uri("/api/mock-interview/start")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "interview_type": "react",
                "job_role": "Senior React Engineer",
                "experience_level": "intermediate",
                "difficulty": "medium",
                "mode": "text",
                "duration_minutes": 30,
                "max_questions": 2
            })
            .to_string(),
        ))
        .unwrap();
    let start_res = app.clone().oneshot(start_req).await.unwrap();
    assert_eq!(start_res.status(), StatusCode::CREATED);
    let start_json = json_body(start_res).await;
    assert_eq!(start_json["status"], "in_progress");
    assert!(start_json["remaining_seconds"].as_i64().unwrap() > 0);
    assert!(start_json["current_question"].is_string());
    let session_id = start_json["id"].as_str().unwrap().to_string();

    // 2. Submit answer 1 -> receives follow-up question
    let ans1_req = Request::builder()
        .method("POST")
        .uri("/api/mock-interview/answer")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "session_id": session_id,
                "answer": "React compares virtual DOM trees using heuristic O(n) diffing."
            })
            .to_string(),
        ))
        .unwrap();
    let ans1_res = app.clone().oneshot(ans1_req).await.unwrap();
    assert_eq!(ans1_res.status(), StatusCode::OK);
    let ans1_json = json_body(ans1_res).await;
    assert_eq!(ans1_json["status"], "in_progress");
    assert_eq!(ans1_json["current_question_index"], 1);
    assert_eq!(
        ans1_json["current_question"],
        "How do keys affect list reconciliation?"
    );

    // 3. Submit answer 2 -> completes interview and computes final_score (avg(80, 90) = 85)
    let ans2_req = Request::builder()
        .method("POST")
        .uri("/api/mock-interview/answer")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "session_id": session_id,
                "answer": "Stable keys let React match sibling elements across renders without remounting."
            })
            .to_string(),
        ))
        .unwrap();
    let ans2_res = app.clone().oneshot(ans2_req).await.unwrap();
    assert_eq!(ans2_res.status(), StatusCode::OK);
    let ans2_json = json_body(ans2_res).await;
    assert_eq!(ans2_json["status"], "completed");
    assert_eq!(ans2_json["report"]["final_score"], 85);

    // 4. Get session by ID (owner succeeds, other user gets 403)
    let get_req = Request::builder()
        .method("GET")
        .uri(format!("/api/mock-interview/{session_id}"))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(get_req).await.unwrap().status(),
        StatusCode::OK
    );

    let other_token = state
        .auth_service
        .jwt_service()
        .sign_access_token("other-user", "o@example.com", UserRole::Candidate)
        .unwrap();
    let forbidden_req = Request::builder()
        .method("GET")
        .uri(format!("/api/mock-interview/{session_id}"))
        .header(header::AUTHORIZATION, format!("Bearer {other_token}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(forbidden_req).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );

    // 5. Start a second session and end it early
    let start2_req = Request::builder()
        .method("POST")
        .uri("/api/mock-interview/start")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "interview_type": "system_design",
                "job_role": "Staff Engineer",
                "experience_level": "advanced",
                "difficulty": "hard"
            })
            .to_string(),
        ))
        .unwrap();
    let start2_res = app.clone().oneshot(start2_req).await.unwrap();
    let session2_id = json_body(start2_res).await["id"].as_str().unwrap().to_string();

    let end_req = Request::builder()
        .method("POST")
        .uri("/api/mock-interview/end")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(json!({ "session_id": session2_id }).to_string()))
        .unwrap();
    let end_res = app.clone().oneshot(end_req).await.unwrap();
    assert_eq!(end_res.status(), StatusCode::OK);
    assert_eq!(json_body(end_res).await["status"], "completed");

    // 6. History shows 2 sessions
    let hist_req = Request::builder()
        .method("GET")
        .uri("/api/mock-interview/history?page=1&limit=10")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let hist_res = app.oneshot(hist_req).await.unwrap();
    assert_eq!(hist_res.status(), StatusCode::OK);
    assert_eq!(json_body(hist_res).await["total"], 2);
}
