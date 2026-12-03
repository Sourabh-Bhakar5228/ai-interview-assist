use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use chrono::{Duration, Utc};
use uuid::Uuid;
use validator::Validate;

use crate::{
    ai::gemini::LearningPlanGenerator,
    errors::{AppError, AppResult},
    models::{DailyStudyTask, LearningLevel, LearningPlan},
    repositories::{
        AnswerRepository, LearningRepository, QuestionFilter, QuestionRepository, UserRepository,
    },
    schemas::{
        learning::{
            CompleteLearningRequest, GenerateLearningPlanRequest, LearningPlanResponse,
            LearningProgressOverviewResponse, LearningRecommendationsResponse,
            WeeklyReportResponse,
        },
        question::QuestionResponse,
    },
};

#[derive(Clone)]
pub struct LearningService {
    learning: Arc<dyn LearningRepository>,
    users: Arc<dyn UserRepository>,
    answers: Arc<dyn AnswerRepository>,
    questions: Arc<dyn QuestionRepository>,
    generator: Arc<dyn LearningPlanGenerator>,
}

impl LearningService {
    pub fn new(
        learning: Arc<dyn LearningRepository>,
        users: Arc<dyn UserRepository>,
        answers: Arc<dyn AnswerRepository>,
        questions: Arc<dyn QuestionRepository>,
        generator: Arc<dyn LearningPlanGenerator>,
    ) -> Self {
        Self {
            learning,
            users,
            answers,
            questions,
            generator,
        }
    }

    pub async fn generate_or_get_plan(
        &self,
        user_id: &str,
        req: GenerateLearningPlanRequest,
    ) -> AppResult<LearningPlanResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let user = self
            .users
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

        let level = req.level.unwrap_or_else(|| infer_level(user.experience));
        let today = Utc::now().date_naive().format("%Y-%m-%d").to_string();

        // Deduplicate: return existing plan for today & level unless force_regenerate is true
        if !req.force_regenerate {
            if let Some(existing) = self
                .learning
                .find_plan_for_date(user_id, &today, level)
                .await?
            {
                return Ok(LearningPlanResponse::from_plan(existing, true));
            }
        }

        let evals = self.answers.list_all_by_user(user_id).await?;
        let (weak_topics, mut revision_reminders) = analyze_weak_topics_and_reminders(&evals);

        let generated = self
            .generator
            .generate_daily_plan(
                level,
                user.target_role.as_deref(),
                &user.skills,
                &weak_topics,
                req.focus_topic.as_deref(),
            )
            .await?;

        if generated.tasks.is_empty() {
            return Err(AppError::ExternalService(
                "AI generated an empty learning plan".to_string(),
            ));
        }

        for r in generated.revision_reminders {
            if !revision_reminders.contains(&r) {
                revision_reminders.push(r);
            }
        }

        let now = Utc::now();
        let tasks: Vec<DailyStudyTask> = generated
            .tasks
            .into_iter()
            .map(|t| DailyStudyTask {
                task_id: Uuid::new_v4().to_string(),
                title: t.title.trim().to_string(),
                topic: t.topic.trim().to_string(),
                subtopic: t.subtopic.trim().to_string(),
                task_type: t.task_type,
                level,
                description: t.description.trim().to_string(),
                estimated_minutes: t.estimated_minutes.clamp(5, 180),
                completed: false,
                completed_at: None,
            })
            .collect();

        let plan = LearningPlan {
            id: None,
            user_id: user_id.to_string(),
            plan_date: today,
            level,
            target_role: user.target_role,
            focus_topics: generated.focus_topics,
            tasks,
            revision_reminders,
            created_at: now,
            updated_at: now,
        };

        let saved = self.learning.upsert_plan(plan).await?;
        Ok(LearningPlanResponse::from_plan(saved, false))
    }

    pub async fn get_recommendations(
        &self,
        user_id: &str,
    ) -> AppResult<LearningRecommendationsResponse> {
        let evals = self.answers.list_all_by_user(user_id).await?;
        let (weak_topics, revision_reminders) = analyze_weak_topics_and_reminders(&evals);

        let mut recommended_questions = Vec::new();
        for topic in weak_topics.iter().take(3) {
            let (qs, _) = self
                .questions
                .list(
                    QuestionFilter {
                        topic: Some(topic.clone()),
                        viewer_user_id: Some(user_id.to_string()),
                        ..Default::default()
                    },
                    1,
                    3,
                )
                .await?;
            for q in qs {
                recommended_questions.push(QuestionResponse::from_question(q, None));
            }
        }

        if recommended_questions.is_empty() {
            let (qs, _) = self
                .questions
                .list(
                    QuestionFilter {
                        viewer_user_id: Some(user_id.to_string()),
                        ..Default::default()
                    },
                    1,
                    5,
                )
                .await?;
            for q in qs {
                recommended_questions.push(QuestionResponse::from_question(q, None));
            }
        }

        Ok(LearningRecommendationsResponse {
            weak_topics,
            revision_reminders,
            recommended_questions,
        })
    }

    pub async fn get_progress(
        &self,
        user_id: &str,
    ) -> AppResult<LearningProgressOverviewResponse> {
        let progress = self.learning.get_or_init_progress(user_id).await?;
        let today = Utc::now().date_naive().format("%Y-%m-%d").to_string();
        let today_plan = self
            .learning
            .find_latest_plan_for_date(user_id, &today)
            .await?;

        Ok(LearningProgressOverviewResponse::from_parts(
            progress,
            today_plan.as_ref(),
        ))
    }

    pub async fn complete_learning(
        &self,
        user_id: &str,
        req: CompleteLearningRequest,
    ) -> AppResult<LearningProgressOverviewResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        if req.task_id.is_none() && req.completed_topic.is_none() {
            return Err(AppError::Validation(
                "Provide task_id and/or completed_topic".to_string(),
            ));
        }

        let mut progress = self.learning.get_or_init_progress(user_id).await?;
        let today_naive = Utc::now().date_naive();
        let today_str = today_naive.format("%Y-%m-%d").to_string();

        let mut updated_plan = None;

        if let Some(task_id) = &req.task_id {
            let mut plan = if let Some(pid) = &req.plan_id {
                self.learning
                    .find_plan_by_id(pid)
                    .await?
                    .ok_or_else(|| AppError::NotFound("Learning plan not found".to_string()))?
            } else {
                self.learning
                    .find_latest_plan_for_date(user_id, &today_str)
                    .await?
                    .ok_or_else(|| {
                        AppError::NotFound("No active learning plan found for today".to_string())
                    })?
            };

            if plan.user_id != user_id {
                return Err(AppError::Forbidden(
                    "You do not have access to this learning plan".to_string(),
                ));
            }

            let task = plan
                .tasks
                .iter_mut()
                .find(|t| &t.task_id == task_id)
                .ok_or_else(|| AppError::NotFound("Task not found in learning plan".to_string()))?;

            if !task.completed {
                task.completed = true;
                task.completed_at = Some(Utc::now());
                progress.total_tasks_completed += 1;
                progress.record_activity(today_naive);
            }

            plan.updated_at = Utc::now();
            updated_plan = Some(self.learning.upsert_plan(plan).await?);
        }

        if let Some(topic) = req.completed_topic {
            let clean = topic.trim().to_string();
            if !clean.is_empty()
                && !progress
                    .completed_topics
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case(&clean))
            {
                progress.completed_topics.push(clean);
                progress.record_activity(today_naive);
            }
        }

        let saved_progress = self.learning.save_progress(progress).await?;
        let plan_ref = if updated_plan.is_some() {
            updated_plan
        } else {
            self.learning
                .find_latest_plan_for_date(user_id, &today_str)
                .await?
        };

        Ok(LearningProgressOverviewResponse::from_parts(
            saved_progress,
            plan_ref.as_ref(),
        ))
    }

    pub async fn get_weekly_report(&self, user_id: &str) -> AppResult<WeeklyReportResponse> {
        let now = Utc::now();
        let week_end_date = now.date_naive();
        let week_start_date = week_end_date - Duration::days(6);
        let week_start = week_start_date.format("%Y-%m-%d").to_string();
        let week_end = week_end_date.format("%Y-%m-%d").to_string();

        let plans = self.learning.list_plans_since(user_id, &week_start).await?;
        let progress = self.learning.get_or_init_progress(user_id).await?;
        let all_evals = self.answers.list_all_by_user(user_id).await?;

        let week_cutoff = now - Duration::days(7);
        let week_evals: Vec<_> = all_evals
            .iter()
            .filter(|e| e.created_at >= week_cutoff)
            .collect();

        let answers_evaluated_this_week = week_evals.len();
        let average_score_this_week = if week_evals.is_empty() {
            0.0
        } else {
            let sum: u64 = week_evals.iter().map(|e| e.overall_score as u64).sum();
            ((sum as f64 / week_evals.len() as f64) * 10.0).round() / 10.0
        };

        let tasks_completed_this_week: usize = plans
            .iter()
            .flat_map(|p| p.tasks.iter())
            .filter(|t| t.completed)
            .count();

        let (weak_topics, revision_reminders) = analyze_weak_topics_and_reminders(&all_evals);

        Ok(WeeklyReportResponse {
            week_start,
            week_end,
            current_streak_days: progress.current_streak_days,
            tasks_completed_this_week,
            plans_generated_this_week: plans.len(),
            answers_evaluated_this_week,
            average_score_this_week,
            completed_topics: progress.completed_topics,
            weak_topics,
            revision_reminders,
        })
    }
}

fn infer_level(experience_years: u32) -> LearningLevel {
    match experience_years {
        0..=1 => LearningLevel::Beginner,
        2..=4 => LearningLevel::Intermediate,
        _ => LearningLevel::Advanced,
    }
}

fn analyze_weak_topics_and_reminders(
    evals: &[crate::models::AnswerEvaluation],
) -> (Vec<String>, Vec<String>) {
    let mut topic_scores: BTreeMap<String, (u64, u64, chrono::DateTime<Utc>)> = BTreeMap::new();
    let mut rec_counts: HashMap<String, u64> = HashMap::new();

    for e in evals {
        let entry = topic_scores
            .entry(e.topic.clone())
            .or_insert((0, 0, e.created_at));
        entry.0 += e.overall_score as u64;
        entry.1 += 1;
        if e.created_at > entry.2 {
            entry.2 = e.created_at;
        }
        for rt in &e.recommended_topics {
            *rec_counts.entry(rt.clone()).or_insert(0) += 1;
        }
    }

    let mut weak_topics = Vec::new();
    let mut reminders = Vec::new();
    let stale_cutoff = Utc::now() - Duration::days(3);

    for (topic, (sum, count, last_seen)) in topic_scores {
        let avg = sum as f64 / count as f64;
        if avg < 75.0 {
            weak_topics.push(topic.clone());
            reminders.push(format!("Revise {topic} (recent avg: {avg:.1}/100)"));
        } else if last_seen < stale_cutoff {
            reminders.push(format!("Spaced repetition due for {topic}"));
        }
    }

    for (rt, _) in rec_counts {
        if !weak_topics.contains(&rt) && weak_topics.len() < 5 {
            weak_topics.push(rt);
        }
    }

    (weak_topics, reminders)
}
