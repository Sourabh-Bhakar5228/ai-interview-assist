use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillMetric {
    pub skill: String,
    pub average_score: f64,
    pub attempts: u64,
    pub proficiency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyPerformancePoint {
    pub date: String,
    pub average_score: f64,
    pub evaluations_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopicProgressMetric {
    pub topic: String,
    pub completed: u64,
    pub total: u64,
    pub average_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodingPerformanceSummary {
    pub total_submissions: u64,
    pub accepted_submissions: u64,
    pub accuracy_percentage: f64,
    pub average_execution_time_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterviewHistoryPoint {
    pub session_id: String,
    pub interview_type: String,
    pub job_role: String,
    pub final_score: u8,
    pub date: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DashboardAnalyticsResponse {
    pub total_questions_attempted: u64,
    pub total_questions_completed: u64,
    pub average_answer_score: f64,
    pub coding_accuracy: f64,
    pub mock_interview_score: f64,
    pub learning_streak: u32,
    pub strongest_skills: Vec<SkillMetric>,
    pub weakest_skills: Vec<SkillMetric>,
    pub weekly_improvement: f64,
    pub interview_readiness_score: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct PerformanceAnalyticsResponse {
    pub answer_quality_trends: Vec<DailyPerformancePoint>,
    pub topic_progress: Vec<TopicProgressMetric>,
    pub coding_performance: CodingPerformanceSummary,
    pub mock_interview_history: Vec<InterviewHistoryPoint>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SkillsAnalyticsResponse {
    pub skills: Vec<SkillMetric>,
    pub strongest_skills: Vec<SkillMetric>,
    pub weakest_skills: Vec<SkillMetric>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WeeklyAnalyticsResponse {
    pub days: Vec<DailyPerformancePoint>,
    pub current_week_average: f64,
    pub previous_week_average: f64,
    pub weekly_improvement: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsRecommendationsResponse {
    pub skill_assessments: Vec<SkillMetric>,
    pub recommended_activities: Vec<String>,
    pub summary: String,
}
