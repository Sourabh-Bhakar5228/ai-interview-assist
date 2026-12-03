use std::sync::Arc;

use chrono::{Duration, Utc};
use validator::Validate;

use crate::{
    ai::gemini::MockInterviewer,
    errors::{AppError, AppResult},
    interview::{scoring::compute_final_interview_score, session::ensure_session_active},
    models::{
        Difficulty, InterviewReport, InterviewStatus, InterviewType, LearningLevel,
        MockInterviewSession, TranscriptTurn,
    },
    repositories::{AnswerRepository, InterviewRepository, UserRepository},
    schemas::interview::{
        EndInterviewRequest, InterviewHistoryQuery, MockInterviewResponse,
        PaginatedInterviewHistoryResponse, StartInterviewRequest, SubmitInterviewAnswerRequest,
    },
};

#[derive(Clone)]
pub struct InterviewService {
    interviews: Arc<dyn InterviewRepository>,
    users: Arc<dyn UserRepository>,
    answers: Arc<dyn AnswerRepository>,
    ai: Arc<dyn MockInterviewer>,
}

impl InterviewService {
    pub fn new(
        interviews: Arc<dyn InterviewRepository>,
        users: Arc<dyn UserRepository>,
        answers: Arc<dyn AnswerRepository>,
        ai: Arc<dyn MockInterviewer>,
    ) -> Self {
        Self {
            interviews,
            users,
            answers,
            ai,
        }
    }

    pub async fn start_interview(
        &self,
        user_id: &str,
        req: StartInterviewRequest,
    ) -> AppResult<MockInterviewResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let user = self
            .users
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

        let evals = self.answers.list_all_by_user(user_id).await?;
        let weak_areas: Vec<String> = evals
            .iter()
            .filter(|e| e.overall_score < 75)
            .map(|e| e.topic.clone())
            .take(5)
            .collect();

        let opening_q = self
            .ai
            .generate_opening_question(
                interview_type_label(req.interview_type),
                req.job_role.trim(),
                level_label(req.experience_level),
                difficulty_label(req.difficulty),
                req.company.as_deref(),
                &user.skills,
                &weak_areas,
            )
            .await?;

        let now = Utc::now();
        let duration_minutes = req.duration_minutes.unwrap_or(30);
        let max_questions = req.max_questions.unwrap_or(5);

        let session = MockInterviewSession {
            id: None,
            user_id: user_id.to_string(),
            interview_type: req.interview_type,
            job_role: req.job_role.trim().to_string(),
            experience_level: req.experience_level,
            difficulty: req.difficulty,
            mode: req.mode,
            company: req.company.map(|c| c.trim().to_string()),
            status: InterviewStatus::InProgress,
            duration_minutes,
            max_questions,
            current_question_index: 0,
            transcript: vec![TranscriptTurn {
                turn_index: 0,
                question: opening_q,
                answer: None,
                score: None,
                feedback: None,
                asked_at: now,
                answered_at: None,
            }],
            report: None,
            started_at: now,
            expires_at: now + Duration::minutes(duration_minutes as i64),
            ended_at: None,
        };

        let saved = self.interviews.create(session).await?;
        Ok(MockInterviewResponse::from(saved))
    }

    pub async fn submit_answer(
        &self,
        user_id: &str,
        req: SubmitInterviewAnswerRequest,
    ) -> AppResult<MockInterviewResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let mut session = self
            .interviews
            .find_by_id(&req.session_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Interview session not found".to_string()))?;

        if !ensure_session_active(&mut session, user_id)? {
            let saved = self.interviews.update(session).await?;
            return Ok(MockInterviewResponse::from(saved));
        }

        let transcript_summary = format_transcript(&session.transcript);
        let current_idx = session.current_question_index;
        let current_question = session
            .transcript
            .get(current_idx)
            .map(|t| t.question.clone())
            .ok_or_else(|| AppError::Internal("Missing current interview question".to_string()))?;

        let should_ask_follow_up = current_idx + 1 < session.max_questions;

        let (score, feedback, follow_up) = self
            .ai
            .evaluate_turn(
                &session.job_role,
                difficulty_label(session.difficulty),
                &transcript_summary,
                &current_question,
                req.answer.trim(),
                should_ask_follow_up,
            )
            .await?;

        let now = Utc::now();
        if let Some(turn) = session.transcript.get_mut(current_idx) {
            turn.answer = Some(req.answer.trim().to_string());
            turn.score = Some(score);
            turn.feedback = Some(feedback);
            turn.answered_at = Some(now);
        }

        if should_ask_follow_up {
            let next_q = follow_up.unwrap_or_else(|| {
                "Can you walk through a real-world trade-off you encountered with this?".to_string()
            });
            let next_idx = current_idx + 1;
            session.current_question_index = next_idx;
            session.transcript.push(TranscriptTurn {
                turn_index: next_idx,
                question: next_q,
                answer: None,
                score: None,
                feedback: None,
                asked_at: now,
                answered_at: None,
            });
        } else {
            let final_score = compute_final_interview_score(&session.transcript);
            let summary_text = format_transcript(&session.transcript);
            let report = self
                .ai
                .generate_final_report(&session.job_role, &summary_text, final_score)
                .await?;
            session.status = InterviewStatus::Completed;
            session.ended_at = Some(now);
            session.report = Some(report);
        }

        let updated = self.interviews.update(session).await?;
        Ok(MockInterviewResponse::from(updated))
    }

    pub async fn end_interview(
        &self,
        user_id: &str,
        req: EndInterviewRequest,
    ) -> AppResult<MockInterviewResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let mut session = self
            .interviews
            .find_by_id(&req.session_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Interview session not found".to_string()))?;

        if session.user_id != user_id {
            return Err(AppError::Forbidden(
                "You do not have access to this interview session".to_string(),
            ));
        }

        if session.status == InterviewStatus::InProgress {
            let final_score = compute_final_interview_score(&session.transcript);
            let summary_text = format_transcript(&session.transcript);
            let report: InterviewReport = self
                .ai
                .generate_final_report(&session.job_role, &summary_text, final_score)
                .await?;
            session.status = InterviewStatus::Completed;
            session.ended_at = Some(Utc::now());
            session.report = Some(report);
            session = self.interviews.update(session).await?;
        }

        Ok(MockInterviewResponse::from(session))
    }

    pub async fn get_interview(
        &self,
        user_id: &str,
        id: &str,
    ) -> AppResult<MockInterviewResponse> {
        let session = self
            .interviews
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Interview session not found".to_string()))?;

        if session.user_id != user_id {
            return Err(AppError::Forbidden(
                "You do not have access to this interview session".to_string(),
            ));
        }

        Ok(MockInterviewResponse::from(session))
    }

    pub async fn get_history(
        &self,
        user_id: &str,
        query: InterviewHistoryQuery,
    ) -> AppResult<PaginatedInterviewHistoryResponse> {
        let page = query.page.unwrap_or(1).max(1);
        let limit = query.limit.unwrap_or(20).clamp(1, 100);

        let (items, total) = self
            .interviews
            .list_by_user(user_id, page, limit)
            .await?;

        let total_pages = if total == 0 { 0 } else { total.div_ceil(limit) };

        Ok(PaginatedInterviewHistoryResponse {
            items: items.into_iter().map(MockInterviewResponse::from).collect(),
            total,
            page,
            limit,
            total_pages,
        })
    }
}

fn format_transcript(turns: &[TranscriptTurn]) -> String {
    turns
        .iter()
        .map(|t| {
            let ans = t.answer.as_deref().unwrap_or("[pending]");
            format!("Q{}: {}\nA{}: {}", t.turn_index + 1, t.question, t.turn_index + 1, ans)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn interview_type_label(t: InterviewType) -> &'static str {
    match t {
        InterviewType::Technical => "technical",
        InterviewType::Hr => "HR/behavioral",
        InterviewType::Javascript => "JavaScript",
        InterviewType::React => "React",
        InterviewType::Nodejs => "Node.js",
        InterviewType::MernFullStack => "MERN full-stack",
        InterviewType::SystemDesign => "system design",
        InterviewType::ProjectBased => "project-based",
        InterviewType::CompanySpecific => "company-specific",
    }
}

fn level_label(l: LearningLevel) -> &'static str {
    match l {
        LearningLevel::Beginner => "beginner",
        LearningLevel::Intermediate => "intermediate",
        LearningLevel::Advanced => "advanced",
    }
}

fn difficulty_label(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "easy",
        Difficulty::Medium => "medium",
        Difficulty::Hard => "hard",
    }
}
