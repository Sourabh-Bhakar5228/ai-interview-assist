use std::sync::Arc;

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
    ai::gemini::{ParsedJdPayload, ParsedResumePayload, ResumeAnalyzer, ResumeComparisonPayload},
    build_app,
    config::Settings,
    errors::AppResult,
    models::{
        ActionTokenPurpose, ActionTokenRecord, JobDescriptionAnalysis, ParsedProject,
        RefreshTokenRecord, ResumeDocument, ResumeFileType, ResumeReport, User, UserRole,
    },
    repositories::{ResumeRepository, TokenRepository, UserRepository},
    schemas::user::UpdateProfileRequest,
    state::AppState,
    utils::resume_parser::validate_and_detect_file_type,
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
struct InMemoryResumeRepo {
    resumes: Mutex<Vec<ResumeDocument>>,
    jds: Mutex<Vec<JobDescriptionAnalysis>>,
    reports: Mutex<Vec<ResumeReport>>,
}

#[async_trait]
impl ResumeRepository for InMemoryResumeRepo {
    async fn save_resume(&self, mut resume: ResumeDocument) -> AppResult<ResumeDocument> {
        resume.id = Some(ObjectId::new());
        let mut list = self.resumes.lock().await;
        list.push(resume.clone());
        Ok(resume)
    }
    async fn find_resume_by_id(&self, id: &str) -> AppResult<Option<ResumeDocument>> {
        let list = self.resumes.lock().await;
        Ok(list
            .iter()
            .find(|r| r.id_hex().as_deref() == Some(id))
            .cloned())
    }
    async fn find_latest_resume_by_user(&self, user_id: &str) -> AppResult<Option<ResumeDocument>> {
        let list = self.resumes.lock().await;
        Ok(list.iter().rev().find(|r| r.user_id == user_id).cloned())
    }
    async fn update_resume(&self, resume: ResumeDocument) -> AppResult<ResumeDocument> {
        Ok(resume)
    }
    async fn save_jd(&self, mut jd: JobDescriptionAnalysis) -> AppResult<JobDescriptionAnalysis> {
        jd.id = Some(ObjectId::new());
        let mut list = self.jds.lock().await;
        list.push(jd.clone());
        Ok(jd)
    }
    async fn find_jd_by_id(&self, id: &str) -> AppResult<Option<JobDescriptionAnalysis>> {
        let list = self.jds.lock().await;
        Ok(list
            .iter()
            .find(|j| j.id_hex().as_deref() == Some(id))
            .cloned())
    }
    async fn find_latest_jd_by_user(
        &self,
        user_id: &str,
    ) -> AppResult<Option<JobDescriptionAnalysis>> {
        let list = self.jds.lock().await;
        Ok(list.iter().rev().find(|j| j.user_id == user_id).cloned())
    }
    async fn save_report(&self, mut report: ResumeReport) -> AppResult<ResumeReport> {
        report.id = Some(ObjectId::new());
        let mut list = self.reports.lock().await;
        list.push(report.clone());
        Ok(report)
    }
    async fn find_latest_report_by_user(&self, user_id: &str) -> AppResult<Option<ResumeReport>> {
        let list = self.reports.lock().await;
        Ok(list.iter().rev().find(|r| r.user_id == user_id).cloned())
    }
}

struct MockResumeAnalyzer;
#[async_trait]
impl ResumeAnalyzer for MockResumeAnalyzer {
    async fn parse_resume(&self, _resume_text: &str) -> AppResult<ParsedResumePayload> {
        Ok(ParsedResumePayload {
            parsed_skills: vec!["Rust".to_string(), "Axum".to_string(), "MongoDB".to_string()],
            parsed_experience: vec!["Senior Backend Engineer at Acme (3 years)".to_string()],
            parsed_projects: vec![ParsedProject {
                name: "InterviewIQ".to_string(),
                description: "AI interview platform".to_string(),
                technologies: vec!["Rust".to_string(), "Next.js".to_string()],
            }],
        })
    }

    async fn parse_jd(
        &self,
        _title: &str,
        _company: Option<&str>,
        _raw_text: &str,
    ) -> AppResult<ParsedJdPayload> {
        Ok(ParsedJdPayload {
            required_skills: vec!["Rust".to_string(), "Kubernetes".to_string()],
            preferred_skills: vec!["Redis".to_string()],
            key_responsibilities: vec!["Design distributed APIs".to_string()],
        })
    }

    async fn compare_and_generate_report(
        &self,
        _resume_text: &str,
        _jd_text: Option<&str>,
        _focus: Option<&str>,
    ) -> AppResult<ResumeComparisonPayload> {
        Ok(ResumeComparisonPayload {
            match_score: 82.0,
            resume_strengths: vec!["Strong Rust and Axum experience".to_string()],
            missing_skills: vec!["Kubernetes".to_string()],
            skill_gaps: vec!["Production Kubernetes orchestration".to_string()],
            experience_questions: vec!["How did you scale your Axum services?".to_string()],
            project_questions: vec!["Walk through InterviewIQ's architecture.".to_string()],
            technical_questions: vec!["Explain Tokio's async runtime.".to_string()],
            hr_questions: vec!["Describe a challenging cross-team conflict.".to_string()],
            preparation_roadmap: vec!["Review Kubernetes deployments and HPA".to_string()],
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
        jwt_secret: "test_secret_key_for_interviewiq_resume_tests".to_string(),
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
fn unit_file_validation_rejects_spoofed_signatures() {
    assert!(validate_and_detect_file_type("resume.txt", b"hello world").is_err());
    assert!(validate_and_detect_file_type("resume.pdf", b"NOT_A_PDF").is_err());
    assert_eq!(
        validate_and_detect_file_type("resume.pdf", b"%PDF-1.4 (Resume text)").unwrap(),
        ResumeFileType::Pdf
    );
    assert_eq!(
        validate_and_detect_file_type("resume.docx", b"PK\x03\x04dummy").unwrap(),
        ResumeFileType::Docx
    );
}

#[tokio::test]
async fn test_resume_upload_jd_analyze_and_report() {
    let storage_dir = std::env::temp_dir().join("interviewiq_resume_test_store");
    let state = AppState::for_tests_with_resumes(
        test_settings(),
        Arc::new(DummyUserRepo),
        Arc::new(DummyTokenRepo),
        Arc::new(InMemoryResumeRepo::default()),
        Arc::new(MockResumeAnalyzer),
        storage_dir.clone(),
    );
    let app = build_app(state.clone());

    let token = state
        .auth_service
        .jwt_service()
        .sign_access_token("res-user-1", "r@example.com", UserRole::Candidate)
        .unwrap();

    // 1. Multipart PDF upload
    let boundary = "----InterviewIQBoundary";
    let pdf_bytes = b"%PDF-1.4 (Senior Rust Engineer with Axum MongoDB and Next.js experience)";
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"my_resume.pdf\"\r\nContent-Type: application/pdf\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(pdf_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let upload_req = Request::builder()
        .method("POST")
        .uri("/api/resume/upload")
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(body))
        .unwrap();
    let upload_res = app.clone().oneshot(upload_req).await.unwrap();
    assert_eq!(upload_res.status(), StatusCode::CREATED);
    let upload_json = json_body(upload_res).await;
    // Storage path must NEVER be exposed in response
    assert!(upload_json.get("storage_path").is_none());
    assert_eq!(upload_json["parsed_skills"][0], "Rust");

    // 2. Analyze JD
    let jd_req = Request::builder()
        .method("POST")
        .uri("/api/jd/analyze")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "title": "Senior Rust Backend Engineer",
                "company": "CloudCorp",
                "job_description": "We need a Rust engineer experienced in Axum, Kubernetes, and distributed systems."
            })
            .to_string(),
        ))
        .unwrap();
    let jd_res = app.clone().oneshot(jd_req).await.unwrap();
    assert_eq!(jd_res.status(), StatusCode::CREATED);
    let jd_id = json_body(jd_res).await["id"].as_str().unwrap().to_string();

    // 3. Analyze resume against JD
    let analyze_req = Request::builder()
        .method("POST")
        .uri("/api/resume/analyze")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(json!({ "jd_id": jd_id }).to_string()))
        .unwrap();
    let analyze_res = app.clone().oneshot(analyze_req).await.unwrap();
    assert_eq!(analyze_res.status(), StatusCode::OK);
    let report_json = json_body(analyze_res).await;
    assert_eq!(report_json["match_score"], 82);
    assert_eq!(report_json["missing_skills"][0], "Kubernetes");

    // 4. Get latest report
    let get_report_req = Request::builder()
        .method("GET")
        .uri("/api/resume/report")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(get_report_req).await.unwrap().status(),
        StatusCode::OK
    );

    // 5. Generate resume-based questions
    let gen_q_req = Request::builder()
        .method("POST")
        .uri("/api/resume/generate-questions")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(json!({ "focus": "System Design" }).to_string()))
        .unwrap();
    let gen_q_res = app.oneshot(gen_q_req).await.unwrap();
    assert_eq!(gen_q_res.status(), StatusCode::OK);
    let gen_q_json = json_body(gen_q_res).await;
    assert!(!gen_q_json["project_questions"].as_array().unwrap().is_empty());

    let _ = tokio::fs::remove_dir_all(&storage_dir).await;
}
