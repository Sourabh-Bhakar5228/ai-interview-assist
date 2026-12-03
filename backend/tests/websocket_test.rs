use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use chrono::{Duration, Utc};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use mongodb::bson::oid::ObjectId;
use serde_json::{json, Value};
use tokio::{net::TcpListener, sync::Mutex};
use tokio_tungstenite::{connect_async, tungstenite::Message as WsMessage};
use tower::ServiceExt;

use interviewiq_backend::{
    ai::gemini::MockInterviewer,
    build_app,
    config::Settings,
    errors::AppResult,
    models::{
        ActionTokenPurpose, ActionTokenRecord, AnswerEvaluation, Difficulty, InterviewMode,
        InterviewReport, InterviewStatus, InterviewType, LearningLevel, MockInterviewSession,
        RefreshTokenRecord, TranscriptTurn, User, UserRole,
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

struct SeededInterviewRepo {
    sessions: Mutex<Vec<MockInterviewSession>>,
}

#[async_trait]
impl InterviewRepository for SeededInterviewRepo {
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
        _u: &str,
        _p: u64,
        _l: u64,
    ) -> AppResult<(Vec<MockInterviewSession>, u64)> {
        Ok((vec![], 0))
    }
    async fn list_all_by_user(&self, _u: &str) -> AppResult<Vec<MockInterviewSession>> {
        Ok(vec![])
    }
}

struct MockWsInterviewer;
#[async_trait]
impl MockInterviewer for MockWsInterviewer {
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
        Ok("Opening question".to_string())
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
        Ok((
            88,
            "Clear explanation.".to_string(),
            Some("Follow-up question?".to_string()),
        ))
    }
    async fn generate_final_report(
        &self,
        _r: &str,
        _ts: &str,
        final_score: u8,
    ) -> AppResult<InterviewReport> {
        Ok(InterviewReport {
            final_score,
            strengths: vec![],
            weaknesses: vec![],
            recommended_revision_topics: vec![],
            summary: "Done".to_string(),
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
        jwt_secret: "test_secret_key_for_interviewiq_ws_tests".to_string(),
        jwt_access_expires_in_secs: 900,
        jwt_refresh_expires_in_secs: 604800,
        auth_rate_limit_max_requests: 100,
        auth_rate_limit_window_secs: 60,
        webrtc_stun_urls: vec!["stun:stun.l.google.com:19302".to_string()],
        webrtc_turn_url: Some("turn:turn.example.com:3478".to_string()),
        webrtc_turn_username: Some("turn_user".to_string()),
        webrtc_turn_credential: Some("turn_pass".to_string()),
    }
}

#[tokio::test]
async fn test_ice_config_and_ws_signaling_lifecycle() {
    let user_oid = ObjectId::new();
    let user_id = user_oid.to_hex();
    let session_oid = ObjectId::new();
    let session_id = session_oid.to_hex();
    let now = Utc::now();

    let user = User {
        id: Some(user_oid),
        name: "Frank".to_string(),
        email: "frank@example.com".to_string(),
        password_hash: "hash".to_string(),
        role: UserRole::Candidate,
        is_verified: true,
        experience: 2,
        target_role: Some("Backend Engineer".to_string()),
        skills: vec!["Rust".to_string()],
        created_at: now,
        updated_at: now,
    };

    let session = MockInterviewSession {
        id: Some(session_oid),
        user_id: user_id.clone(),
        interview_type: InterviewType::Technical,
        job_role: "Backend Engineer".to_string(),
        experience_level: LearningLevel::Intermediate,
        difficulty: Difficulty::Medium,
        mode: InterviewMode::Video,
        company: None,
        status: InterviewStatus::InProgress,
        duration_minutes: 30,
        max_questions: 3,
        current_question_index: 0,
        transcript: vec![TranscriptTurn {
            turn_index: 0,
            question: "Explain Tokio's work-stealing scheduler.".to_string(),
            answer: None,
            score: None,
            feedback: None,
            asked_at: now,
            answered_at: None,
        }],
        report: None,
        started_at: now,
        expires_at: now + Duration::minutes(30),
        ended_at: None,
    };

    let state = AppState::for_tests_with_interviews(
        test_settings(),
        Arc::new(StaticUserRepo { user }),
        Arc::new(DummyTokenRepo),
        Arc::new(DummyAnswerRepo),
        Arc::new(SeededInterviewRepo {
            sessions: Mutex::new(vec![session]),
        }),
        Arc::new(MockWsInterviewer),
    );
    let app = build_app(state.clone());

    let token = state
        .auth_service
        .jwt_service()
        .sign_access_token(&user_id, "frank@example.com", UserRole::Candidate)
        .unwrap();

    // 1. ICE config endpoint returns STUN & TURN config
    let ice_req = Request::builder()
        .method("GET")
        .uri(format!("/api/mock-interview/{session_id}/ice-config"))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let ice_res = app.clone().oneshot(ice_req).await.unwrap();
    assert_eq!(ice_res.status(), StatusCode::OK);
    let bytes = ice_res.into_body().collect().await.unwrap().to_bytes();
    let ice_json: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(ice_json["ice_servers"].as_array().unwrap().len(), 2);

    // 2. Spawn live server on 127.0.0.1:0 for real WebSocket test
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let ws_url = format!("ws://{addr}/api/mock-interview/{session_id}/ws?token={token}");
    let (mut ws_stream, _) = connect_async(&ws_url).await.unwrap();

    // Expect SessionReady
    let first = ws_stream.next().await.unwrap().unwrap();
    let ready_json: Value = serde_json::from_str(first.to_text().unwrap()).unwrap();
    assert_eq!(ready_json["type"], "session_ready");
    assert_eq!(ready_json["recording_allowed"], false);

    // Ping -> Pong
    ws_stream
        .send(WsMessage::Text(json!({ "type": "ping" }).to_string().into()))
        .await
        .unwrap();
    let pong = ws_stream.next().await.unwrap().unwrap();
    let pong_json: Value = serde_json::from_str(pong.to_text().unwrap()).unwrap();
    assert_eq!(pong_json["type"], "pong");

    // Recording consent toggle
    ws_stream
        .send(WsMessage::Text(
            json!({ "type": "recording_consent", "consented": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let consent = ws_stream.next().await.unwrap().unwrap();
    let consent_json: Value = serde_json::from_str(consent.to_text().unwrap()).unwrap();
    assert_eq!(consent_json["type"], "consent_updated");
    assert_eq!(consent_json["recording_allowed"], true);

    // Candidate transcript -> AI response
    ws_stream
        .send(WsMessage::Text(
            json!({ "type": "candidate_transcript", "text": "Tokio balances tasks across worker queues." })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let ai_msg = ws_stream.next().await.unwrap().unwrap();
    let ai_json: Value = serde_json::from_str(ai_msg.to_text().unwrap()).unwrap();
    assert_eq!(ai_json["type"], "ai_response");
    assert_eq!(ai_json["session"]["current_question"], "Follow-up question?");
}
