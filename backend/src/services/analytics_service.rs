use std::sync::Arc;

use crate::{
    ai::gemini::AnalyticsAdvisor,
    errors::AppResult,
    repositories::{round1, AnalyticsRepository},
    schemas::analytics::{
        AnalyticsRecommendationsResponse, DashboardAnalyticsResponse, PerformanceAnalyticsResponse,
        SkillsAnalyticsResponse, WeeklyAnalyticsResponse,
    },
};

#[derive(Clone)]
pub struct AnalyticsService {
    repo: Arc<dyn AnalyticsRepository>,
    advisor: Arc<dyn AnalyticsAdvisor>,
}

impl AnalyticsService {
    pub fn new(repo: Arc<dyn AnalyticsRepository>, advisor: Arc<dyn AnalyticsAdvisor>) -> Self {
        Self { repo, advisor }
    }

    pub async fn get_dashboard(&self, user_id: &str) -> AppResult<DashboardAnalyticsResponse> {
        let m = self.repo.aggregate_user_metrics(user_id).await?;

        let mut strongest = m.skills.clone();
        strongest.sort_by(|a, b| {
            b.average_score
                .partial_cmp(&a.average_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        strongest.truncate(5);

        let mut weakest = m.skills.clone();
        weakest.sort_by(|a, b| {
            a.average_score
                .partial_cmp(&b.average_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        weakest.truncate(5);

        let weekly_improvement = if m.previous_week_avg == 0.0 {
            0.0
        } else {
            round1(m.current_week_avg - m.previous_week_avg)
        };

        let streak_score = ((m.learning_streak as f64) * 10.0).min(100.0);
        let readiness = (m.average_answer_score * 0.35
            + m.coding.accuracy_percentage * 0.25
            + m.mock_interview_score * 0.25
            + streak_score * 0.15)
            .round()
            .clamp(0.0, 100.0) as u8;

        Ok(DashboardAnalyticsResponse {
            total_questions_attempted: m.total_questions_attempted,
            total_questions_completed: m.total_questions_completed,
            average_answer_score: m.average_answer_score,
            coding_accuracy: m.coding.accuracy_percentage,
            mock_interview_score: m.mock_interview_score,
            learning_streak: m.learning_streak,
            strongest_skills: strongest,
            weakest_skills: weakest,
            weekly_improvement,
            interview_readiness_score: readiness,
        })
    }

    pub async fn get_performance(&self, user_id: &str) -> AppResult<PerformanceAnalyticsResponse> {
        let m = self.repo.aggregate_user_metrics(user_id).await?;
        Ok(PerformanceAnalyticsResponse {
            answer_quality_trends: m.daily_points,
            topic_progress: m.topic_progress,
            coding_performance: m.coding,
            mock_interview_history: m.interview_history,
        })
    }

    pub async fn get_skills(&self, user_id: &str) -> AppResult<SkillsAnalyticsResponse> {
        let m = self.repo.aggregate_user_metrics(user_id).await?;

        let mut strongest = m.skills.clone();
        strongest.sort_by(|a, b| {
            b.average_score
                .partial_cmp(&a.average_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        strongest.truncate(5);

        let mut weakest = m.skills.clone();
        weakest.sort_by(|a, b| {
            a.average_score
                .partial_cmp(&b.average_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        weakest.truncate(5);

        Ok(SkillsAnalyticsResponse {
            skills: m.skills,
            strongest_skills: strongest,
            weakest_skills: weakest,
        })
    }

    pub async fn get_weekly(&self, user_id: &str) -> AppResult<WeeklyAnalyticsResponse> {
        let m = self.repo.aggregate_user_metrics(user_id).await?;
        let weekly_improvement = if m.previous_week_avg == 0.0 {
            0.0
        } else {
            round1(m.current_week_avg - m.previous_week_avg)
        };

        let recent_days: Vec<_> = m.daily_points.into_iter().rev().take(7).rev().collect();

        Ok(WeeklyAnalyticsResponse {
            days: recent_days,
            current_week_average: m.current_week_avg,
            previous_week_average: m.previous_week_avg,
            weekly_improvement,
        })
    }

    pub async fn get_recommendations(
        &self,
        user_id: &str,
    ) -> AppResult<AnalyticsRecommendationsResponse> {
        let m = self.repo.aggregate_user_metrics(user_id).await?;
        let skills_summary = if m.skills.is_empty() {
            "No evaluated skills yet".to_string()
        } else {
            m.skills
                .iter()
                .map(|s| format!("{}: {} ({:.1})", s.skill, s.proficiency, s.average_score))
                .collect::<Vec<_>>()
                .join(", ")
        };

        match self
            .advisor
            .generate_recommendations(
                &skills_summary,
                m.coding.accuracy_percentage,
                m.mock_interview_score,
                m.learning_streak,
            )
            .await
        {
            Ok(advice) => Ok(AnalyticsRecommendationsResponse {
                skill_assessments: m.skills,
                recommended_activities: advice.recommended_activities,
                summary: advice.summary,
            }),
            Err(_) => {
                // Deterministic fallback if Gemini API key is not configured
                let mut activities = Vec::new();
                for s in m.skills.iter().filter(|s| s.average_score < 70.0).take(3) {
                    activities.push(format!(
                        "Practice {} fundamentals and answer 3 {} questions",
                        s.skill, s.skill
                    ));
                }
                if m.coding.accuracy_percentage < 70.0 {
                    activities.push(
                        "Solve 2 medium DSA coding problems and review edge cases".to_string(),
                    );
                }
                if activities.is_empty() {
                    activities.push(
                        "Take a full-length mock interview to maintain readiness".to_string(),
                    );
                }

                Ok(AnalyticsRecommendationsResponse {
                    skill_assessments: m.skills,
                    recommended_activities: activities,
                    summary: "Recommendations generated from your stored InterviewIQ metrics."
                        .to_string(),
                })
            }
        }
    }
}
