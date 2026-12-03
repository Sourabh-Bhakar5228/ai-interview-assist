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
    ai::gemini::{GeneratedQuestionPayload, QuestionGenerator},
    build_app,
    config::Settings,
    errors::AppResult,
    models::{
        ActionTokenPurpose, ActionTokenRecord, Difficulty, Question, RefreshTokenRecord, User,
        UserQuestionProgress, UserRole,
    },
    repositories::{QuestionFilter, QuestionRepository, TokenRepository, UserRepository},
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
struct InMemoryQuestionRepo {
    questions: Mutex<Vec<Question>>,
    progress: Mutex<HashMap<(String, String), UserQuestionProgress>>,
}

#[async_trait]
impl QuestionRepository for InMemoryQuestionRepo {
    async fn create(&self, mut question: Question) -> AppResult<Question> {
        if question.id.is_none() {
            question.id = Some(ObjectId::new());
        }
        let mut qs = self.questions.lock().await;
        qs.push(question.clone());
        Ok(question)
    }

    async fn find_by_id(&self, id: &str) -> AppResult<Option<Question>> {
        let qs = self.questions.lock().await;
        Ok(qs.iter().find(|q| q.id_hex().as_deref() == Some(id)).cloned())
    }

    async fn list(
        &self,
        filter: QuestionFilter,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<Question>, u64)> {
        let qs = self.questions.lock().await;
        let filtered: Vec<Question> = qs
            .iter()
            .filter(|q| {
                if filter.mine_only {
                    if q.created_by.as_deref() != filter.viewer_user_id.as_deref() {
                        return false;
                    }
                } else if let Some(owner) = &q.created_by {
                    if filter.viewer_user_id.as_deref() != Some(owner.as_str()) {
                        return false;
                    }
                }

                if let Some(topic) = &filter.topic {
                    if !q.topic.eq_ignore_ascii_case(topic) {
                        return false;
                    }
                }
                if let Some(sub) = &filter.subtopic {
                    if !q.subtopic.eq_ignore_ascii_case(sub) {
                        return false;
                    }
                }
                if let Some(diff) = filter.difficulty {
                    if q.difficulty != diff {
                        return false;
                    }
                }
                if let Some(tag) = &filter.tag {
                    if !q.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                        return false;
                    }
                }
                if let Some(search) = &filter.search {
                    let s = search.to_lowercase();
                    let hay = format!(
                        "{} {} {} {} {}",
                        q.title,
                        q.question,
                        q.topic,
                        q.subtopic,
                        q.tags.join(" ")
                    )
                    .to_lowercase();
                    if !hay.contains(&s) {
                        return false;
                    }
                }
                if let Some(ids) = &filter.only_question_ids {
                    let qid = q.id_hex().unwrap_or_default();
                    if !ids.contains(&qid) {
                        return false;
                    }
                }
                true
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

    async fn toggle_bookmark(
        &self,
        user_id: &str,
        question_id: &str,
    ) -> AppResult<UserQuestionProgress> {
        let mut map = self.progress.lock().await;
        let now = Utc::now();
        let entry = map
            .entry((user_id.to_string(), question_id.to_string()))
            .or_insert_with(|| UserQuestionProgress {
                id: Some(ObjectId::new()),
                user_id: user_id.to_string(),
                question_id: question_id.to_string(),
                is_bookmarked: false,
                is_completed: false,
                completed_at: None,
                updated_at: now,
            });
        entry.is_bookmarked = !entry.is_bookmarked;
        entry.updated_at = now;
        Ok(entry.clone())
    }

    async fn toggle_completed(
        &self,
        user_id: &str,
        question_id: &str,
    ) -> AppResult<UserQuestionProgress> {
        let mut map = self.progress.lock().await;
        let now = Utc::now();
        let entry = map
            .entry((user_id.to_string(), question_id.to_string()))
            .or_insert_with(|| UserQuestionProgress {
                id: Some(ObjectId::new()),
                user_id: user_id.to_string(),
                question_id: question_id.to_string(),
                is_bookmarked: false,
                is_completed: false,
                completed_at: None,
                updated_at: now,
            });
        entry.is_completed = !entry.is_completed;
        entry.completed_at = if entry.is_completed { Some(now) } else { None };
        entry.updated_at = now;
        Ok(entry.clone())
    }

    async fn get_user_progress_map(
        &self,
        user_id: &str,
        question_ids: &[String],
    ) -> AppResult<HashMap<String, UserQuestionProgress>> {
        let map = self.progress.lock().await;
        let mut out = HashMap::new();
        for qid in question_ids {
            if let Some(p) = map.get(&(user_id.to_string(), qid.clone())) {
                out.insert(qid.clone(), p.clone());
            }
        }
        Ok(out)
    }

    async fn get_all_user_progress(&self, user_id: &str) -> AppResult<Vec<UserQuestionProgress>> {
        let map = self.progress.lock().await;
        Ok(map
            .values()
            .filter(|p| p.user_id == user_id)
            .cloned()
            .collect())
    }

    async fn list_all_visible(&self, viewer_user_id: Option<&str>) -> AppResult<Vec<Question>> {
        let qs = self.questions.lock().await;
        Ok(qs
            .iter()
            .filter(|q| match &q.created_by {
                None => true,
                Some(owner) => viewer_user_id == Some(owner.as_str()),
            })
            .cloned()
            .collect())
    }
}

struct MockGeminiGenerator;

#[async_trait]
impl QuestionGenerator for MockGeminiGenerator {
    async fn generate_question(
        &self,
        topic: &str,
        subtopic: &str,
        difficulty: Difficulty,
        _focus: Option<&str>,
    ) -> AppResult<GeneratedQuestionPayload> {
        Ok(GeneratedQuestionPayload {
            title: format!("Mastering {subtopic} in {topic}"),
            topic: topic.to_string(),
            subtopic: subtopic.to_string(),
            difficulty,
            question: format!("Explain how {subtopic} works in {topic} and its trade-offs."),
            simple_explanation: "A concise mental model for beginners.".to_string(),
            interview_ready_answer: "A structured senior-level explanation covering edge cases."
                .to_string(),
            real_world_example: "Used in production API request pipelines.".to_string(),
            code_example: "function demo() { return true; }".to_string(),
            common_mistakes: vec!["Ignoring memory retention".to_string()],
            follow_up_questions: vec!["How would you benchmark this?".to_string()],
            tags: vec![topic.to_lowercase(), subtopic.to_lowercase()],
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
        jwt_secret: "test_secret_key_for_interviewiq_question_tests".to_string(),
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
    let state = AppState::for_tests_with_questions(
        test_settings(),
        Arc::new(DummyUserRepo),
        Arc::new(DummyTokenRepo),
        Arc::new(InMemoryQuestionRepo::default()),
        Arc::new(MockGeminiGenerator),
    );
    let app = build_app(state.clone());
    (app, state)
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn test_categories_create_search_filter_and_pagination() {
    let (app, state) = test_app();
    let token = state
        .auth_service
        .jwt_service()
        .sign_access_token("user-1", "u1@example.com", UserRole::Candidate)
        .unwrap();

    // 1. Categories endpoint
    let cat_req = Request::builder()
        .method("GET")
        .uri("/api/questions/categories")
        .body(Body::empty())
        .unwrap();
    let cat_res = app.clone().oneshot(cat_req).await.unwrap();
    assert_eq!(cat_res.status(), StatusCode::OK);
    let cats = json_body(cat_res).await;
    assert!(cats.as_array().unwrap().len() >= 14);

    // 2. Create user-specific question (requires auth)
    let create_payload = json!({
        "title": "Understanding Closures",
        "topic": "JavaScript",
        "subtopic": "Closures",
        "difficulty": "medium",
        "question": "What is a closure in JavaScript and how does lexical scoping enable it?",
        "simple_explanation": "A function that remembers variables from its outer scope.",
        "interview_ready_answer": "A closure is the combination of a function bundled with references to its surrounding lexical environment.",
        "real_world_example": "Debouncing, memoization, and private state in module patterns.",
        "code_example": "function counter() { let n = 0; return () => ++n; }",
        "common_mistakes": ["Loop var capture bug", "Unintended memory leaks"],
        "follow_up_questions": ["How does V8 optimize closure contexts?"],
        "tags": ["javascript", "closures", "scope"]
    });

    let create_req = Request::builder()
        .method("POST")
        .uri("/api/questions")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(create_payload.to_string()))
        .unwrap();
    let create_res = app.clone().oneshot(create_req).await.unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let created_json = json_body(create_res).await;
    let qid = created_json["id"].as_str().unwrap().to_string();

    // 3. Search & filter by topic/difficulty
    let search_req = Request::builder()
        .method("GET")
        .uri("/api/questions?q=lexical&difficulty=medium&page=1&limit=10")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let search_res = app.clone().oneshot(search_req).await.unwrap();
    assert_eq!(search_res.status(), StatusCode::OK);
    let search_json = json_body(search_res).await;
    assert_eq!(search_json["total"], 1);
    assert_eq!(search_json["items"][0]["id"], qid);

    // 4. Filter by topic route
    let topic_req = Request::builder()
        .method("GET")
        .uri("/api/questions/topic/JavaScript")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let topic_res = app.clone().oneshot(topic_req).await.unwrap();
    assert_eq!(topic_res.status(), StatusCode::OK);
    assert_eq!(json_body(topic_res).await["total"], 1);

    // 5. Private question cannot be read by another user -> 403
    let other_token = state
        .auth_service
        .jwt_service()
        .sign_access_token("user-2", "u2@example.com", UserRole::Candidate)
        .unwrap();
    let other_req = Request::builder()
        .method("GET")
        .uri(format!("/api/questions/{qid}"))
        .header(header::AUTHORIZATION, format!("Bearer {other_token}"))
        .body(Body::empty())
        .unwrap();
    let other_res = app.oneshot(other_req).await.unwrap();
    assert_eq!(other_res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_generate_bookmark_complete_and_progress() {
    let (app, state) = test_app();
    let token = state
        .auth_service
        .jwt_service()
        .sign_access_token("user-1", "u1@example.com", UserRole::Candidate)
        .unwrap();

    // 1. Generate question via Gemini
    let gen_req = Request::builder()
        .method("POST")
        .uri("/api/questions/generate")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "topic": "Rust",
                "subtopic": "Ownership & Borrowing",
                "difficulty": "hard",
                "save": true
            })
            .to_string(),
        ))
        .unwrap();
    let gen_res = app.clone().oneshot(gen_req).await.unwrap();
    assert_eq!(gen_res.status(), StatusCode::CREATED);
    let gen_json = json_body(gen_res).await;
    assert_eq!(gen_json["is_ai_generated"], true);
    let qid = gen_json["id"].as_str().unwrap().to_string();

    // 2. Bookmark question
    let bm_req = Request::builder()
        .method("POST")
        .uri(format!("/api/questions/{qid}/bookmark"))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let bm_res = app.clone().oneshot(bm_req).await.unwrap();
    assert_eq!(bm_res.status(), StatusCode::OK);
    assert_eq!(json_body(bm_res).await["is_bookmarked"], true);

    // 3. Complete question
    let comp_req = Request::builder()
        .method("POST")
        .uri(format!("/api/questions/{qid}/complete"))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let comp_res = app.clone().oneshot(comp_req).await.unwrap();
    assert_eq!(comp_res.status(), StatusCode::OK);
    assert_eq!(json_body(comp_res).await["is_completed"], true);

    // 4. Learning progress summary
    let prog_req = Request::builder()
        .method("GET")
        .uri("/api/questions/progress")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let prog_res = app.oneshot(prog_req).await.unwrap();
    assert_eq!(prog_res.status(), StatusCode::OK);
    let prog_json = json_body(prog_res).await;
    assert_eq!(prog_json["total_questions"], 1);
    assert_eq!(prog_json["completed_count"], 1);
    assert_eq!(prog_json["bookmarked_count"], 1);
    assert_eq!(prog_json["completion_percentage"], 100.0);
}
