use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use interviewiq_backend::{
    ai::gemini::{AnalyticsAdvicePayload, AnalyticsAdvisor},
    build_app,
    config::Settings,
    errors::AppResult,
    models::{ActionTokenPurpose, ActionTokenRecord, RefreshTokenRecord, User, UserRole},
    repositories::{
        classify_proficiency, AggregatedUserMetrics, AnalyticsRepository, TokenRepository,
        UserRepository,
    },
    schemas::{
        analytics::{
            CodingPerformanceSummary, DailyPerformancePoint, InterviewHistoryPoint, SkillMetric,
            TopicProgressMetric,
        },
        user::UpdateProfileRequest,
    },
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

struct SeededAnalyticsRepo;

#[async_trait]
impl AnalyticsRepository for SeededAnalyticsRepo {
    async fn aggregate_user_metrics(&self, _user_id: &str) -> AppResult<AggregatedUserMetrics> {
        Ok(AggregatedUserMetrics {
            total_questions_attempted: 18,
            total_questions_completed: 12,
            average_answer_score: 78.0,
            coding: CodingPerformanceSummary {
                total_submissions: 10,
                accepted_submissions: 8,
                accuracy_percentage: 80.0,
                average_execution_time_ms: 42.5,
            },
            mock_interview_score: 82.0,
            learning_streak: 5,
            skills: vec![
                SkillMetric {
                    skill: "JavaScript".to_string(),
                    average_score: 88.0,
                    attempts: 6,
                    proficiency: classify_proficiency(88.0).to_string(),
                },
                SkillMetric {
                    skill: "React".to_string(),
                    average_score: 72.0,
                    attempts: 4,
                    proficiency: classify_proficiency(72.0).to_string(),
                },
                SkillMetric {
                    skill: "Node.js".to_string(),
                    average_score: 55.0,
                    attempts: 3,
                    proficiency: classify_proficiency(55.0).to_string(),
                },
                SkillMetric {
                    skill: "DSA".to_string(),
                    average_score: 45.0,
                    attempts: 2,
                    proficiency: classify_proficiency(45.0).to_string(),
                },
            ],
            daily_points: vec![
                DailyPerformancePoint {
                    date: "2026-12-01".to_string(),
                    average_score: 72.0,
                    evaluations_count: 3,
                },
                DailyPerformancePoint {
                    date: "2026-12-03".to_string(),
                    average_score: 84.0,
                    evaluations_count: 4,
                },
            ],
            topic_progress: vec![TopicProgressMetric {
                topic: "JavaScript".to_string(),
                completed: 8,
                total: 10,
                average_score: 88.0,
            }],
            interview_history: vec![InterviewHistoryPoint {
                session_id: "sess-1".to_string(),
                interview_type: "React".to_string(),
                job_role: "Frontend Engineer".to_string(),
                final_score: 82,
                date: "2026-12-03".to_string(),
            }],
            current_week_avg: 82.0,
            previous_week_avg: 70.0,
        })
    }
}

struct MockAdvisor;

#[async_trait]
impl AnalyticsAdvisor for MockAdvisor {
    async fn generate_recommendations(
        &self,
        _skills_summary: &str,
        _coding_accuracy: f64,
        _mock_interview_score: f64,
        _learning_streak: u32,
    ) -> AppResult<AnalyticsAdvicePayload> {
        Ok(AnalyticsAdvicePayload {
            recommended_activities: vec![
                "Review Node.js Streams and Event Loop".to_string(),
                "Solve 3 medium DSA tree/graph problems".to_string(),
            ],
            summary: "Strong JavaScript foundation; focus next on Node.js and DSA.".to_string(),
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
        jwt_secret: "test_secret_key_for_interviewiq_analytics_tests".to_string(),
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
async fn test_all_analytics_endpoints() {
    let state = AppState::for_tests_with_analytics(
        test_settings(),
        Arc::new(DummyUserRepo),
        Arc::new(DummyTokenRepo),
        Arc::new(SeededAnalyticsRepo),
        Arc::new(MockAdvisor),
    );
    let app = build_app(state.clone());

    let token = state
        .auth_service
        .jwt_service()
        .sign_access_token("ana-1", "ana@example.com", UserRole::Candidate)
        .unwrap();

    // 1. Dashboard
    let dash_req = Request::builder()
        .method("GET")
        .uri("/api/analytics/dashboard")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let dash_res = app.clone().oneshot(dash_req).await.unwrap();
    assert_eq!(dash_res.status(), StatusCode::OK);
    let dash = json_body(dash_res).await;
    assert_eq!(dash["total_questions_attempted"], 18);
    assert_eq!(dash["total_questions_completed"], 12);
    assert_eq!(dash["coding_accuracy"], 80.0);
    assert_eq!(dash["weekly_improvement"], 12.0);
    assert_eq!(dash["strongest_skills"][0]["skill"], "JavaScript");
    assert_eq!(dash["weakest_skills"][0]["skill"], "DSA");
    assert!(dash["interview_readiness_score"].as_u64().unwrap() > 0);

    // 2. Performance
    let perf_req = Request::builder()
        .method("GET")
        .uri("/api/analytics/performance")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let perf_res = app.clone().oneshot(perf_req).await.unwrap();
    assert_eq!(perf_res.status(), StatusCode::OK);
    let perf = json_body(perf_res).await;
    assert_eq!(perf["answer_quality_trends"].as_array().unwrap().len(), 2);
    assert_eq!(perf["mock_interview_history"].as_array().unwrap().len(), 1);

    // 3. Skills
    let skills_req = Request::builder()
        .method("GET")
        .uri("/api/analytics/skills")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let skills_res = app.clone().oneshot(skills_req).await.unwrap();
    assert_eq!(skills_res.status(), StatusCode::OK);
    let skills = json_body(skills_res).await;
    assert_eq!(skills["skills"][0]["proficiency"], "Strong");
    assert_eq!(skills["skills"][3]["proficiency"], "Needs improvement");

    // 4. Weekly
    let weekly_req = Request::builder()
        .method("GET")
        .uri("/api/analytics/weekly")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let weekly_res = app.clone().oneshot(weekly_req).await.unwrap();
    assert_eq!(weekly_res.status(), StatusCode::OK);
    assert_eq!(json_body(weekly_res).await["weekly_improvement"], 12.0);

    // 5. Recommendations
    let rec_req = Request::builder()
        .method("GET")
        .uri("/api/analytics/recommendations")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let rec_res = app.oneshot(rec_req).await.unwrap();
    assert_eq!(rec_res.status(), StatusCode::OK);
    let rec = json_body(rec_res).await;
    assert_eq!(rec["recommended_activities"].as_array().unwrap().len(), 2);
}
