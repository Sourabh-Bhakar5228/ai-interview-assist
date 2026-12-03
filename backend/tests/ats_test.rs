use std::{
    collections::HashMap,
    io::{Cursor, Write},
    sync::Arc,
};

use async_trait::async_trait;
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use mongodb::bson::oid::ObjectId;
use serde_json::{json, Value};
use tokio::sync::Mutex;
use tower::ServiceExt;
use zip::{write::SimpleFileOptions, ZipWriter};

use interviewiq_backend::{
    ai::gemini::{AtsAiEngine, RawAtsAnalysisPayload, StructuredResumeParsePayload},
    build_app,
    config::Settings,
    errors::{AppError, AppResult},
    models::{
        ActionTokenPurpose, ActionTokenRecord, AtsJobDescription, AtsReport, AtsResume,
        CandidateProfile, ParsedProject, RefreshTokenRecord, ResumeAnalysisSession, User,
    },
    repositories::{AtsRepository, TokenRepository, UserRepository},
    schemas::user::UpdateProfileRequest,
    state::AppState,
};

#[derive(Default)]
struct InMemoryUserRepo {
    users: Mutex<HashMap<String, User>>,
}

#[async_trait]
impl UserRepository for InMemoryUserRepo {
    async fn create(&self, mut user: User) -> AppResult<User> {
        let mut map = self.users.lock().await;
        if map.values().any(|u| u.email == user.email) {
            return Err(AppError::Conflict("Email already exists".to_string()));
        }
        let oid = ObjectId::new();
        user.id = Some(oid);
        map.insert(oid.to_hex(), user.clone());
        Ok(user)
    }
    async fn find_by_email(&self, email: &str) -> AppResult<Option<User>> {
        let map = self.users.lock().await;
        let norm = email.to_lowercase();
        Ok(map.values().find(|u| u.email == norm).cloned())
    }
    async fn find_by_id(&self, id: &str) -> AppResult<Option<User>> {
        let map = self.users.lock().await;
        Ok(map.get(id).cloned())
    }
    async fn update_profile(&self, id: &str, _r: UpdateProfileRequest) -> AppResult<User> {
        let map = self.users.lock().await;
        map.get(id)
            .cloned()
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))
    }
    async fn update_password(&self, _id: &str, _h: &str) -> AppResult<()> {
        Ok(())
    }
    async fn mark_verified(&self, _id: &str) -> AppResult<()> {
        Ok(())
    }
}

#[derive(Default)]
struct InMemoryTokenRepo {
    refresh: Mutex<HashMap<String, RefreshTokenRecord>>,
}

#[async_trait]
impl TokenRepository for InMemoryTokenRepo {
    async fn store_refresh_token(&self, r: RefreshTokenRecord) -> AppResult<()> {
        self.refresh.lock().await.insert(r.token_hash.clone(), r);
        Ok(())
    }
    async fn find_active_refresh_token(&self, h: &str) -> AppResult<Option<RefreshTokenRecord>> {
        Ok(self.refresh.lock().await.get(h).cloned())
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
struct InMemoryAtsRepo {
    resumes: Mutex<Vec<AtsResume>>,
    sessions: Mutex<Vec<ResumeAnalysisSession>>,
    jds: Mutex<Vec<AtsJobDescription>>,
    reports: Mutex<Vec<AtsReport>>,
    profiles: Mutex<HashMap<ObjectId, CandidateProfile>>,
}

#[async_trait]
impl AtsRepository for InMemoryAtsRepo {
    async fn save_resume(&self, mut resume: AtsResume) -> AppResult<AtsResume> {
        resume.id = Some(ObjectId::new());
        self.resumes.lock().await.push(resume.clone());
        Ok(resume)
    }
    async fn find_resume_by_id(&self, id: &str) -> AppResult<Option<AtsResume>> {
        Ok(self
            .resumes
            .lock()
            .await
            .iter()
            .find(|r| r.id_hex().as_deref() == Some(id))
            .cloned())
    }
    async fn update_resume(&self, resume: AtsResume) -> AppResult<AtsResume> {
        let mut list = self.resumes.lock().await;
        if let Some(existing) = list.iter_mut().find(|r| r.id == resume.id) {
            *existing = resume.clone();
        }
        Ok(resume)
    }
    async fn list_resumes_by_user(&self, user_id: &ObjectId) -> AppResult<Vec<AtsResume>> {
        Ok(self
            .resumes
            .lock()
            .await
            .iter()
            .filter(|r| r.user_id.as_ref() == Some(user_id))
            .cloned()
            .collect())
    }
    async fn delete_expired_temp_resumes(&self) -> AppResult<Vec<String>> {
        Ok(vec![])
    }
    async fn save_session(
        &self,
        mut session: ResumeAnalysisSession,
    ) -> AppResult<ResumeAnalysisSession> {
        session.id = Some(ObjectId::new());
        self.sessions.lock().await.push(session.clone());
        Ok(session)
    }
    async fn find_session_by_hash(
        &self,
        token_hash: &str,
    ) -> AppResult<Option<ResumeAnalysisSession>> {
        Ok(self
            .sessions
            .lock()
            .await
            .iter()
            .find(|s| s.session_token_hash == token_hash)
            .cloned())
    }
    async fn update_session(&self, session: ResumeAnalysisSession) -> AppResult<()> {
        let mut list = self.sessions.lock().await;
        if let Some(existing) = list.iter_mut().find(|s| s.id == session.id) {
            *existing = session;
        }
        Ok(())
    }
    async fn save_jd(&self, mut jd: AtsJobDescription) -> AppResult<AtsJobDescription> {
        jd.id = Some(ObjectId::new());
        self.jds.lock().await.push(jd.clone());
        Ok(jd)
    }
    async fn claim_jd(&self, jd_id: &ObjectId, user_id: &ObjectId) -> AppResult<()> {
        let mut list = self.jds.lock().await;
        if let Some(jd) = list.iter_mut().find(|j| j.id.as_ref() == Some(jd_id)) {
            jd.user_id = Some(*user_id);
        }
        Ok(())
    }
    async fn find_report_by_content_hash(
        &self,
        resume_id: &ObjectId,
        content_hash: &str,
    ) -> AppResult<Option<AtsReport>> {
        Ok(self
            .reports
            .lock()
            .await
            .iter()
            .find(|r| &r.resume_id == resume_id && r.content_hash == content_hash)
            .cloned())
    }
    async fn save_report(&self, mut report: AtsReport) -> AppResult<AtsReport> {
        report.id = Some(ObjectId::new());
        self.reports.lock().await.push(report.clone());
        Ok(report)
    }
    async fn find_report_by_id(&self, id: &str) -> AppResult<Option<AtsReport>> {
        Ok(self
            .reports
            .lock()
            .await
            .iter()
            .find(|r| r.id_hex().as_deref() == Some(id))
            .cloned())
    }
    async fn find_latest_report_by_resume(
        &self,
        resume_id: &ObjectId,
    ) -> AppResult<Option<AtsReport>> {
        Ok(self
            .reports
            .lock()
            .await
            .iter()
            .rev()
            .find(|r| &r.resume_id == resume_id)
            .cloned())
    }
    async fn claim_report(&self, report_id: &ObjectId, user_id: &ObjectId) -> AppResult<()> {
        let mut list = self.reports.lock().await;
        if let Some(r) = list.iter_mut().find(|r| r.id.as_ref() == Some(report_id)) {
            r.user_id = Some(*user_id);
        }
        Ok(())
    }
    async fn find_profile_by_user(
        &self,
        user_id: &ObjectId,
    ) -> AppResult<Option<CandidateProfile>> {
        Ok(self.profiles.lock().await.get(user_id).cloned())
    }
    async fn upsert_profile(&self, profile: CandidateProfile) -> AppResult<CandidateProfile> {
        self.profiles
            .lock()
            .await
            .insert(profile.user_id, profile.clone());
        Ok(profile)
    }
}

#[derive(Default)]
struct MockAtsAi {
    fail_next: Mutex<bool>,
    general_calls: Mutex<usize>,
}

#[async_trait]
impl AtsAiEngine for MockAtsAi {
    async fn parse_structured_resume(
        &self,
        _resume_text: &str,
    ) -> AppResult<StructuredResumeParsePayload> {
        Ok(StructuredResumeParsePayload {
            candidate_name: Some("Grace Hopper".to_string()),
            candidate_email: Some("grace@example.com".to_string()),
            candidate_phone: Some("+1-555-0100".to_string()),
            skills: vec!["Rust".to_string(), "Axum".to_string(), "MongoDB".to_string()],
            experience: vec!["Senior Systems Engineer (5 years)".to_string()],
            projects: vec![ParsedProject {
                name: "Compiler Pipeline".to_string(),
                description: "Built distributed build toolchain".to_string(),
                technologies: vec!["Rust".to_string()],
            }],
            education: vec!["PhD Computer Science".to_string()],
        })
    }

    async fn analyze_general_ats(&self, _resume_text: &str) -> AppResult<RawAtsAnalysisPayload> {
        if *self.fail_next.lock().await {
            return Err(AppError::ExternalService("Gemini API 503".to_string()));
        }
        *self.general_calls.lock().await += 1;
        Ok(RawAtsAnalysisPayload {
            keyword_match_score: 80.0,
            skills_match_score: 85.0,
            experience_relevance_score: 90.0,
            formatting_score: 75.0,
            matched_keywords: vec!["Rust".to_string(), "Axum".to_string()],
            missing_keywords: vec!["Metrics".to_string()],
            strengths: vec!["Clear quantified engineering experience".to_string()],
            weaknesses: vec!["Could highlight more system metrics".to_string()],
            formatting_issues: vec![],
            recommendations: vec!["Quantify latency reductions in bullet points".to_string()],
        })
    }

    async fn analyze_job_specific_ats(
        &self,
        _resume_text: &str,
        _job_description: &str,
    ) -> AppResult<RawAtsAnalysisPayload> {
        if *self.fail_next.lock().await {
            return Err(AppError::ExternalService("Gemini API 503".to_string()));
        }
        Ok(RawAtsAnalysisPayload {
            keyword_match_score: 70.0,
            skills_match_score: 75.0,
            experience_relevance_score: 80.0,
            formatting_score: 85.0,
            matched_keywords: vec!["Rust".to_string(), "MongoDB".to_string()],
            missing_keywords: vec!["Kubernetes".to_string()],
            strengths: vec!["Strong Rust backend match".to_string()],
            weaknesses: vec!["Missing Kubernetes orchestration experience".to_string()],
            formatting_issues: vec![],
            recommendations: vec!["Highlight container orchestration projects if applicable".to_string()],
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
        jwt_secret: "test_secret_key_for_interviewiq_ats_tests".to_string(),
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

fn multipart_body(filename: &str, content_type: &str, bytes: &[u8]) -> (String, Vec<u8>) {
    let boundary = "----InterviewIQAtsBoundary";
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

fn build_sample_docx() -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        zip.start_file("word/document.xml", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(
            b"<w:document><w:body><w:p><w:r><w:t>Grace Hopper Senior Rust Engineer</w:t></w:r></w:p></w:body></w:document>",
        )
        .unwrap();
        zip.finish().unwrap();
    }
    buf.into_inner()
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn test_upload_validation_docx_pdf_empty_and_invalid() {
    let storage_dir = std::env::temp_dir().join("interviewiq_ats_test_1");
    let ats_repo = Arc::new(InMemoryAtsRepo::default());
    let ai = Arc::new(MockAtsAi::default());
    let state = AppState::for_tests_with_ats(
        test_settings(),
        Arc::new(InMemoryUserRepo::default()),
        Arc::new(InMemoryTokenRepo::default()),
        ats_repo,
        ai,
        storage_dir.clone(),
    );
    let app = build_app(state);

    // 1. Invalid file extension -> 400
    let (ct, body) = multipart_body("malware.exe", "application/octet-stream", b"MZ12345");
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/resumes/upload")
                .header(header::CONTENT_TYPE, ct)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 2. Empty file -> 400
    let (ct, body) = multipart_body("empty.pdf", "application/pdf", b"");
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/resumes/upload")
                .header(header::CONTENT_TYPE, ct)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 3. Valid DOCX upload without login -> 201 + session_token
    let docx_bytes = build_sample_docx();
    let (ct, body) = multipart_body(
        "resume.docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        &docx_bytes,
    );
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/resumes/upload")
                .header(header::CONTENT_TYPE, ct)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let docx_json = json_body(res).await;
    assert!(docx_json["session_token"].is_string());
    assert_eq!(docx_json["candidate_name"], "Grace Hopper");

    let _ = std::fs::remove_dir_all(&storage_dir);
}

#[tokio::test]
async fn test_full_ats_workflow_dedup_expiration_failure_and_claim() {
    let storage_dir = std::env::temp_dir().join("interviewiq_ats_test_2");
    let ats_repo = Arc::new(InMemoryAtsRepo::default());
    let ai = Arc::new(MockAtsAi::default());
    let state = AppState::for_tests_with_ats(
        test_settings(),
        Arc::new(InMemoryUserRepo::default()),
        Arc::new(InMemoryTokenRepo::default()),
        Arc::clone(&ats_repo) as Arc<dyn interviewiq_backend::repositories::AtsRepository>,
        Arc::clone(&ai) as Arc<dyn AtsAiEngine>,
        storage_dir.clone(),
    );
    let app = build_app(state);

    // 1. Valid PDF upload without login
    let (ct, body) = multipart_body(
        "grace.pdf",
        "application/pdf",
        b"%PDF-1.4 (Grace Hopper Senior Rust Engineer with Axum and MongoDB)",
    );
    let up_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/resumes/upload")
                .header(header::CONTENT_TYPE, ct)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(up_res.status(), StatusCode::CREATED);
    let up_json = json_body(up_res).await;
    let resume_id = up_json["resume_id"].as_str().unwrap().to_string();
    let session_token = up_json["session_token"].as_str().unwrap().to_string();

    // 2. General ATS analysis (and deduplication on second call)
    let gen_req = Request::builder()
        .method("POST")
        .uri("/api/ats/analyze/general")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-session-token", &session_token)
        .body(Body::from(json!({ "resume_id": resume_id }).to_string()))
        .unwrap();
    let gen_res = app.clone().oneshot(gen_req).await.unwrap();
    assert_eq!(gen_res.status(), StatusCode::OK);
    let gen_json = json_body(gen_res).await;
    assert_eq!(gen_json["deduplicated"], false);
    assert_eq!(*ai.general_calls.lock().await, 1);

    let gen_req2 = Request::builder()
        .method("POST")
        .uri("/api/ats/analyze/general")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-session-token", &session_token)
        .body(Body::from(json!({ "resume_id": resume_id }).to_string()))
        .unwrap();
    let gen_res2 = app.clone().oneshot(gen_req2).await.unwrap();
    assert_eq!(json_body(gen_res2).await["deduplicated"], true);
    assert_eq!(*ai.general_calls.lock().await, 1);

    // 3. Gemini API failure handling -> 502 Bad Gateway
    *ai.fail_next.lock().await = true;
    let fail_req = Request::builder()
        .method("POST")
        .uri("/api/ats/analyze/job-specific")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-session-token", &session_token)
        .body(Body::from(
            json!({
                "resume_id": resume_id,
                "job_description": "Looking for a Rust & Kubernetes distributed systems engineer."
            })
            .to_string(),
        ))
        .unwrap();
    let fail_res = app.clone().oneshot(fail_req).await.unwrap();
    assert_eq!(fail_res.status(), StatusCode::BAD_GATEWAY);
    *ai.fail_next.lock().await = false;

    // 4. Job-specific ATS analysis succeeds
    let jd_req = Request::builder()
        .method("POST")
        .uri("/api/ats/analyze/job-specific")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-session-token", &session_token)
        .body(Body::from(
            json!({
                "resume_id": resume_id,
                "title": "Senior Rust Engineer",
                "job_description": "Looking for a Rust, MongoDB, and Kubernetes distributed systems engineer."
            })
            .to_string(),
        ))
        .unwrap();
    let jd_res = app.clone().oneshot(jd_req).await.unwrap();
    assert_eq!(jd_res.status(), StatusCode::OK);
    let jd_json = json_body(jd_res).await;
    let report_id = jd_json["id"].as_str().unwrap().to_string();
    assert_eq!(jd_json["missing_keywords"][0], "Kubernetes");

    // 5. Unauthorized report access (no token) -> 401
    let unauth_report = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/ats/report/{report_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_report.status(), StatusCode::UNAUTHORIZED);

    // 6. Register & Login -> Claim temporary resume & report
    let reg_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "name": "Grace Hopper",
                        "email": "grace@example.com",
                        "password": "StrongPassword123!"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg_res.status(), StatusCode::CREATED);

    let login_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "email": "grace@example.com",
                        "password": "StrongPassword123!"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_res.status(), StatusCode::OK);
    let access_token = json_body(login_res).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();

    let claim_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/resumes/claim")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {access_token}"))
                .body(Body::from(
                    json!({ "session_token": session_token }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(claim_res.status(), StatusCode::OK);
    let claim_json = json_body(claim_res).await;
    assert_eq!(claim_json["claimed"], true);
    assert_eq!(claim_json["profile"]["name"], "Grace Hopper");

    // 7. Candidate profile & resume history
    let prof_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/users/profile")
                .header(header::AUTHORIZATION, format!("Bearer {access_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prof_res.status(), StatusCode::OK);

    let hist_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/resumes/history")
                .header(header::AUTHORIZATION, format!("Bearer {access_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hist_res.status(), StatusCode::OK);
    assert_eq!(json_body(hist_res).await.as_array().unwrap().len(), 1);

    // 8. Expired temporary session rejected -> 401
    {
        let mut sessions = ats_repo.sessions.lock().await;
        if let Some(s) = sessions.first_mut() {
            s.expires_at = Utc::now() - Duration::hours(1);
        }
    }
    let expired_res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/ats/analyze/general")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-session-token", &session_token)
                .body(Body::from(json!({ "resume_id": resume_id }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(expired_res.status(), StatusCode::UNAUTHORIZED);

    let _ = std::fs::remove_dir_all(&storage_dir);
}
