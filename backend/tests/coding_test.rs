use std::{collections::HashMap, sync::Arc};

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
    ai::evaluators::CodeReviewer,
    build_app,
    coding::{CodeSandbox, ExecutionLimits, SandboxOutput},
    config::Settings,
    errors::AppResult,
    models::{
        ActionTokenPurpose, ActionTokenRecord, CodeReviewFeedback, CodingLanguage, CodingProblem,
        CodingSubmission, Difficulty, RefreshTokenRecord, TestCase, User, UserRole,
    },
    repositories::{CodingRepository, TokenRepository, UserRepository},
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

struct InMemoryCodingRepo {
    problems: Vec<CodingProblem>,
    submissions: Mutex<Vec<CodingSubmission>>,
}

#[async_trait]
impl CodingRepository for InMemoryCodingRepo {
    async fn list_problems(
        &self,
        _d: Option<Difficulty>,
        _t: Option<&str>,
        _p: u64,
        _l: u64,
    ) -> AppResult<(Vec<CodingProblem>, u64)> {
        Ok((self.problems.clone(), self.problems.len() as u64))
    }

    async fn find_problem_by_id(&self, id: &str) -> AppResult<Option<CodingProblem>> {
        Ok(self
            .problems
            .iter()
            .find(|p| p.id_hex().as_deref() == Some(id))
            .cloned())
    }

    async fn create_submission(
        &self,
        mut submission: CodingSubmission,
    ) -> AppResult<CodingSubmission> {
        submission.id = Some(ObjectId::new());
        let mut subs = self.submissions.lock().await;
        subs.push(submission.clone());
        Ok(submission)
    }

    async fn list_submissions(
        &self,
        user_id: &str,
        _problem_id: Option<&str>,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<CodingSubmission>, u64)> {
        let subs = self.submissions.lock().await;
        let filtered: Vec<CodingSubmission> = subs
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
}

struct MockSandbox;

#[async_trait]
impl CodeSandbox for MockSandbox {
    async fn execute(
        &self,
        _language: CodingLanguage,
        code: &str,
        stdin: &str,
        _limits: ExecutionLimits,
    ) -> AppResult<SandboxOutput> {
        if code.contains("TIMEOUT") {
            return Ok(SandboxOutput {
                stdout: String::new(),
                stderr: "Time limit exceeded".to_string(),
                exit_code: 124,
                timed_out: true,
                execution_time_ms: 3000,
            });
        }

        // Echo expected output for seeded Two Sum test cases when code contains "SOLVE"
        let stdout = if code.contains("SOLVE") {
            if stdin.starts_with("2 7") {
                "0 1\n".to_string()
            } else {
                "1 2\n".to_string()
            }
        } else {
            format!("echo:{stdin}")
        };

        Ok(SandboxOutput {
            stdout,
            stderr: String::new(),
            exit_code: 0,
            timed_out: false,
            execution_time_ms: 15,
        })
    }
}

struct MockCodeReviewer;

#[async_trait]
impl CodeReviewer for MockCodeReviewer {
    async fn review_code(
        &self,
        _language: &str,
        _problem_statement: &str,
        _code: &str,
    ) -> AppResult<CodeReviewFeedback> {
        Ok(CodeReviewFeedback {
            logic_analysis: "Uses a hash map for O(1) complement lookup.".to_string(),
            correctness: "Correct for all valid inputs.".to_string(),
            readability_score: 92,
            time_complexity: "O(n)".to_string(),
            space_complexity: "O(n)".to_string(),
            edge_cases: vec!["Duplicate values".to_string(), "Negative numbers".to_string()],
            optimizations: vec!["Pre-allocate map capacity".to_string()],
            overall_summary: "Clean, optimal interview solution.".to_string(),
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
        jwt_secret: "test_secret_key_for_interviewiq_coding_tests".to_string(),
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
async fn test_coding_problems_run_submit_history_and_review() {
    let problem_oid = ObjectId::new();
    let problem_id = problem_oid.to_hex();

    let problem = CodingProblem {
        id: Some(problem_oid),
        title: "Two Sum".to_string(),
        slug: "two-sum".to_string(),
        difficulty: Difficulty::Easy,
        topic: "DSA".to_string(),
        statement: "Find two indices summing to target.".to_string(),
        constraints: vec!["2 <= n <= 10^4".to_string()],
        starter_code: HashMap::from([("rust".to_string(), "fn main() {}".to_string())]),
        test_cases: vec![
            TestCase {
                input: "2 7 11 15\n9".to_string(),
                expected_output: "0 1".to_string(),
                is_sample: true,
            },
            TestCase {
                input: "3 2 4\n6".to_string(),
                expected_output: "1 2".to_string(),
                is_sample: false,
            },
        ],
        time_limit_ms: 3000,
        memory_limit_mb: 128,
        created_at: Utc::now(),
    };

    let state = AppState::for_tests_with_coding(
        test_settings(),
        Arc::new(DummyUserRepo),
        Arc::new(DummyTokenRepo),
        Arc::new(InMemoryCodingRepo {
            problems: vec![problem],
            submissions: Mutex::new(vec![]),
        }),
        Arc::new(MockSandbox),
        Arc::new(MockCodeReviewer),
    );
    let app = build_app(state.clone());

    let token = state
        .auth_service
        .jwt_service()
        .sign_access_token("coder-1", "coder@example.com", UserRole::Candidate)
        .unwrap();

    // 1. Problem detail hides non-sample test cases
    let detail_req = Request::builder()
        .method("GET")
        .uri(format!("/api/coding/problems/{problem_id}"))
        .body(Body::empty())
        .unwrap();
    let detail_res = app.clone().oneshot(detail_req).await.unwrap();
    assert_eq!(detail_res.status(), StatusCode::OK);
    let detail_json = json_body(detail_res).await;
    assert_eq!(detail_json["sample_test_cases"].as_array().unwrap().len(), 1);

    // 2. Run code with custom stdin
    let run_req = Request::builder()
        .method("POST")
        .uri("/api/coding/run")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "language": "python",
                "code": "print(input())",
                "stdin": "hello"
            })
            .to_string(),
        ))
        .unwrap();
    let run_res = app.clone().oneshot(run_req).await.unwrap();
    assert_eq!(run_res.status(), StatusCode::OK);
    assert_eq!(json_body(run_res).await["stdout"], "echo:hello");

    // 3. Submit accepted solution (masks hidden test case details)
    let submit_req = Request::builder()
        .method("POST")
        .uri("/api/coding/submit")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "problem_id": problem_id,
                "language": "rust",
                "code": "// SOLVE"
            })
            .to_string(),
        ))
        .unwrap();
    let submit_res = app.clone().oneshot(submit_req).await.unwrap();
    assert_eq!(submit_res.status(), StatusCode::CREATED);
    let sub_json = json_body(submit_res).await;
    assert_eq!(sub_json["status"], "accepted");
    assert_eq!(sub_json["passed_count"], 2);
    assert_eq!(sub_json["total_count"], 2);
    assert_eq!(sub_json["test_results"][1]["input"], "[hidden]");

    // 4. Submit timeout solution -> time_limit_exceeded
    let tle_req = Request::builder()
        .method("POST")
        .uri("/api/coding/submit")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "problem_id": problem_id,
                "language": "javascript",
                "code": "// TIMEOUT"
            })
            .to_string(),
        ))
        .unwrap();
    let tle_res = app.clone().oneshot(tle_req).await.unwrap();
    assert_eq!(tle_res.status(), StatusCode::CREATED);
    assert_eq!(json_body(tle_res).await["status"], "time_limit_exceeded");

    // 5. Submission history
    let hist_req = Request::builder()
        .method("GET")
        .uri("/api/coding/submissions")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let hist_res = app.clone().oneshot(hist_req).await.unwrap();
    assert_eq!(hist_res.status(), StatusCode::OK);
    assert_eq!(json_body(hist_res).await["total"], 2);

    // 6. AI Code Review
    let review_req = Request::builder()
        .method("POST")
        .uri("/api/coding/review")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "problem_id": problem_id,
                "language": "rust",
                "code": "fn two_sum() {}"
            })
            .to_string(),
        ))
        .unwrap();
    let review_res = app.oneshot(review_req).await.unwrap();
    assert_eq!(review_res.status(), StatusCode::OK);
    let review_json = json_body(review_res).await;
    assert_eq!(review_json["readability_score"], 92);
    assert_eq!(review_json["time_complexity"], "O(n)");
}
