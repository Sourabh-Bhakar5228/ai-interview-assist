use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::{
    models::{DailyStudyTask, LearningLevel, LearningPlan, LearningProgress},
    schemas::question::QuestionResponse,
};

#[derive(Debug, Deserialize, Validate, Default)]
pub struct GenerateLearningPlanRequest {
    pub level: Option<LearningLevel>,
    pub focus_topic: Option<String>,
    #[serde(default)]
    pub force_regenerate: bool,
}

#[derive(Debug, Deserialize, Validate)]
pub struct CompleteLearningRequest {
    pub plan_id: Option<String>,
    pub task_id: Option<String>,
    #[validate(length(min = 2, max = 80, message = "Topic name must be 2-80 characters"))]
    pub completed_topic: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct LearningPlanResponse {
    pub id: String,
    pub user_id: String,
    pub plan_date: String,
    pub level: LearningLevel,
    pub target_role: Option<String>,
    pub focus_topics: Vec<String>,
    pub tasks: Vec<DailyStudyTask>,
    pub revision_reminders: Vec<String>,
    pub reused_existing: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl LearningPlanResponse {
    pub fn from_plan(plan: LearningPlan, reused_existing: bool) -> Self {
        Self {
            id: plan.id_hex().unwrap_or_default(),
            user_id: plan.user_id,
            plan_date: plan.plan_date,
            level: plan.level,
            target_role: plan.target_role,
            focus_topics: plan.focus_topics,
            tasks: plan.tasks,
            revision_reminders: plan.revision_reminders,
            reused_existing,
            created_at: plan.created_at,
            updated_at: plan.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct LearningRecommendationsResponse {
    pub weak_topics: Vec<String>,
    pub revision_reminders: Vec<String>,
    pub recommended_questions: Vec<QuestionResponse>,
}

#[derive(Debug, Serialize)]
pub struct LearningProgressOverviewResponse {
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
    pub last_active_date: Option<String>,
    pub completed_topics: Vec<String>,
    pub total_tasks_completed: u64,
    pub today_tasks_completed: usize,
    pub today_tasks_total: usize,
}

impl LearningProgressOverviewResponse {
    pub fn from_parts(progress: LearningProgress, today_plan: Option<&LearningPlan>) -> Self {
        let (today_tasks_completed, today_tasks_total) = match today_plan {
            Some(plan) => (
                plan.tasks.iter().filter(|t| t.completed).count(),
                plan.tasks.len(),
            ),
            None => (0, 0),
        };

        Self {
            current_streak_days: progress.current_streak_days,
            longest_streak_days: progress.longest_streak_days,
            last_active_date: progress.last_active_date,
            completed_topics: progress.completed_topics,
            total_tasks_completed: progress.total_tasks_completed,
            today_tasks_completed,
            today_tasks_total,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct WeeklyReportResponse {
    pub week_start: String,
    pub week_end: String,
    pub current_streak_days: u32,
    pub tasks_completed_this_week: usize,
    pub plans_generated_this_week: usize,
    pub answers_evaluated_this_week: usize,
    pub average_score_this_week: f64,
    pub completed_topics: Vec<String>,
    pub weak_topics: Vec<String>,
    pub revision_reminders: Vec<String>,
}
