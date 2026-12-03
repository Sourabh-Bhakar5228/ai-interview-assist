use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use chrono::Utc;
use validator::Validate;

use crate::{
    ai::gemini::QuestionGenerator,
    errors::{AppError, AppResult},
    models::Question,
    repositories::{QuestionFilter, QuestionRepository},
    schemas::question::{
        CreateQuestionRequest, GenerateQuestionRequest, LearningProgressResponse,
        PaginatedQuestionsResponse, QuestionListQuery, QuestionResponse, ToggleProgressResponse,
        TopicProgress,
    },
};

#[derive(Clone)]
pub struct QuestionService {
    repo: Arc<dyn QuestionRepository>,
    generator: Arc<dyn QuestionGenerator>,
}

impl QuestionService {
    pub fn new(repo: Arc<dyn QuestionRepository>, generator: Arc<dyn QuestionGenerator>) -> Self {
        Self { repo, generator }
    }

    pub async fn create_question(
        &self,
        user_id: &str,
        req: CreateQuestionRequest,
    ) -> AppResult<QuestionResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let now = Utc::now();
        let question = Question {
            id: None,
            title: req.title.trim().to_string(),
            topic: req.topic.trim().to_string(),
            subtopic: req.subtopic.trim().to_string(),
            difficulty: req.difficulty,
            question: req.question.trim().to_string(),
            simple_explanation: req.simple_explanation.trim().to_string(),
            interview_ready_answer: req.interview_ready_answer.trim().to_string(),
            real_world_example: req.real_world_example.trim().to_string(),
            code_example: req.code_example,
            common_mistakes: clean_list(req.common_mistakes),
            follow_up_questions: clean_list(req.follow_up_questions),
            tags: clean_list(req.tags),
            created_by: Some(user_id.to_string()),
            is_ai_generated: false,
            created_at: now,
            updated_at: now,
        };

        let created = self.repo.create(question).await?;
        Ok(QuestionResponse::from_question(created, None))
    }

    pub async fn generate_question(
        &self,
        user_id: &str,
        req: GenerateQuestionRequest,
    ) -> AppResult<QuestionResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let generated = self
            .generator
            .generate_question(
                req.topic.trim(),
                req.subtopic.trim(),
                req.difficulty,
                req.focus.as_deref(),
            )
            .await?;

        let now = Utc::now();
        let question = Question {
            id: None,
            title: generated.title,
            topic: generated.topic,
            subtopic: generated.subtopic,
            difficulty: generated.difficulty,
            question: generated.question,
            simple_explanation: generated.simple_explanation,
            interview_ready_answer: generated.interview_ready_answer,
            real_world_example: generated.real_world_example,
            code_example: generated.code_example,
            common_mistakes: clean_list(generated.common_mistakes),
            follow_up_questions: clean_list(generated.follow_up_questions),
            tags: clean_list(generated.tags),
            created_by: Some(user_id.to_string()),
            is_ai_generated: true,
            created_at: now,
            updated_at: now,
        };

        if req.save {
            let saved = self.repo.create(question).await?;
            Ok(QuestionResponse::from_question(saved, None))
        } else {
            Ok(QuestionResponse::from_question(question, None))
        }
    }

    pub async fn get_question_by_id(
        &self,
        id: &str,
        viewer_user_id: Option<&str>,
    ) -> AppResult<QuestionResponse> {
        let question = self
            .repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Question not found".to_string()))?;

        ensure_visible(&question, viewer_user_id)?;

        let progress = match viewer_user_id {
            Some(uid) => {
                let qid = question.id_hex().unwrap_or_default();
                self.repo
                    .get_user_progress_map(uid, &[qid.clone()])
                    .await?
                    .remove(&qid)
            }
            None => None,
        };

        Ok(QuestionResponse::from_question(question, progress.as_ref()))
    }

    pub async fn list_questions(
        &self,
        query: QuestionListQuery,
        viewer_user_id: Option<&str>,
    ) -> AppResult<PaginatedQuestionsResponse> {
        let page = query.page.unwrap_or(1).max(1);
        let limit = query.limit.unwrap_or(20).clamp(1, 100);

        let only_question_ids = if query.bookmarked.is_some() || query.completed.is_some() {
            let uid = viewer_user_id.ok_or_else(|| {
                AppError::Unauthorized(
                    "Authentication required to filter by bookmarked or completed".to_string(),
                )
            })?;
            let all_progress = self.repo.get_all_user_progress(uid).await?;
            let matching_ids: Vec<String> = all_progress
                .into_iter()
                .filter(|p| {
                    let b_ok = query.bookmarked.map(|b| p.is_bookmarked == b).unwrap_or(true);
                    let c_ok = query.completed.map(|c| p.is_completed == c).unwrap_or(true);
                    b_ok && c_ok
                })
                .map(|p| p.question_id)
                .collect();
            Some(matching_ids)
        } else {
            None
        };

        let filter = QuestionFilter {
            search: query.q,
            topic: query.topic,
            subtopic: query.subtopic,
            difficulty: query.difficulty,
            tag: query.tag,
            viewer_user_id: viewer_user_id.map(ToOwned::to_owned),
            mine_only: query.mine_only.unwrap_or(false),
            only_question_ids,
        };

        let (questions, total) = self.repo.list(filter, page, limit).await?;

        let progress_map = match viewer_user_id {
            Some(uid) => {
                let ids: Vec<String> = questions.iter().filter_map(|q| q.id_hex()).collect();
                self.repo.get_user_progress_map(uid, &ids).await?
            }
            None => HashMap::new(),
        };

        let items = questions
            .into_iter()
            .map(|q| {
                let qid = q.id_hex().unwrap_or_default();
                let prog = progress_map.get(&qid);
                QuestionResponse::from_question(q, prog)
            })
            .collect();

        let total_pages = if total == 0 {
            0
        } else {
            total.div_ceil(limit)
        };

        Ok(PaginatedQuestionsResponse {
            items,
            total,
            page,
            limit,
            total_pages,
        })
    }

    pub async fn list_by_topic(
        &self,
        topic: &str,
        mut query: QuestionListQuery,
        viewer_user_id: Option<&str>,
    ) -> AppResult<PaginatedQuestionsResponse> {
        query.topic = Some(topic.to_string());
        self.list_questions(query, viewer_user_id).await
    }

    pub async fn toggle_bookmark(
        &self,
        user_id: &str,
        question_id: &str,
    ) -> AppResult<ToggleProgressResponse> {
        let question = self
            .repo
            .find_by_id(question_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Question not found".to_string()))?;
        ensure_visible(&question, Some(user_id))?;

        let qid = question.id_hex().unwrap_or_else(|| question_id.to_string());
        let progress = self.repo.toggle_bookmark(user_id, &qid).await?;

        Ok(ToggleProgressResponse {
            question_id: qid,
            is_bookmarked: progress.is_bookmarked,
            is_completed: progress.is_completed,
        })
    }

    pub async fn toggle_completed(
        &self,
        user_id: &str,
        question_id: &str,
    ) -> AppResult<ToggleProgressResponse> {
        let question = self
            .repo
            .find_by_id(question_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Question not found".to_string()))?;
        ensure_visible(&question, Some(user_id))?;

        let qid = question.id_hex().unwrap_or_else(|| question_id.to_string());
        let progress = self.repo.toggle_completed(user_id, &qid).await?;

        Ok(ToggleProgressResponse {
            question_id: qid,
            is_bookmarked: progress.is_bookmarked,
            is_completed: progress.is_completed,
        })
    }

    pub async fn get_learning_progress(&self, user_id: &str) -> AppResult<LearningProgressResponse> {
        let visible_questions = self.repo.list_all_visible(Some(user_id)).await?;
        let user_progress = self.repo.get_all_user_progress(user_id).await?;

        let progress_by_qid: HashMap<String, _> = user_progress
            .into_iter()
            .map(|p| (p.question_id.clone(), p))
            .collect();

        let total_questions = visible_questions.len() as u64;
        let mut completed_count = 0u64;
        let mut bookmarked_count = 0u64;
        let mut topic_stats: BTreeMap<String, (u64, u64)> = BTreeMap::new();

        for q in &visible_questions {
            let entry = topic_stats.entry(q.topic.clone()).or_insert((0, 0));
            entry.0 += 1;

            if let Some(qid) = q.id_hex() {
                if let Some(prog) = progress_by_qid.get(&qid) {
                    if prog.is_bookmarked {
                        bookmarked_count += 1;
                    }
                    if prog.is_completed {
                        completed_count += 1;
                        entry.1 += 1;
                    }
                }
            }
        }

        let completion_percentage = if total_questions == 0 {
            0.0
        } else {
            ((completed_count as f64 / total_questions as f64) * 1000.0).round() / 10.0
        };

        let by_topic = topic_stats
            .into_iter()
            .map(|(topic, (total, completed))| TopicProgress {
                topic,
                total,
                completed,
            })
            .collect();

        Ok(LearningProgressResponse {
            total_questions,
            completed_count,
            bookmarked_count,
            completion_percentage,
            by_topic,
        })
    }
}

fn ensure_visible(question: &Question, viewer_user_id: Option<&str>) -> AppResult<()> {
    if let Some(owner) = &question.created_by {
        if viewer_user_id != Some(owner.as_str()) {
            return Err(AppError::Forbidden(
                "You do not have access to this private question".to_string(),
            ));
        }
    }
    Ok(())
}

fn clean_list(items: Vec<String>) -> Vec<String> {
    items
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}
