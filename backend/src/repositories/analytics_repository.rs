use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{Duration, Utc};
use futures_util::TryStreamExt;
use mongodb::{
    bson::{doc, Document},
    Collection, Database,
};

use crate::{
    errors::AppResult,
    models::{
        AnswerEvaluation, CodingSubmission, LearningProgress, MockInterviewSession, Question,
        SubmissionStatus, UserQuestionProgress,
    },
    schemas::analytics::{
        CodingPerformanceSummary, DailyPerformancePoint, InterviewHistoryPoint, SkillMetric,
        TopicProgressMetric,
    },
};

#[derive(Debug, Clone)]
pub struct AggregatedUserMetrics {
    pub total_questions_attempted: u64,
    pub total_questions_completed: u64,
    pub average_answer_score: f64,
    pub coding: CodingPerformanceSummary,
    pub mock_interview_score: f64,
    pub learning_streak: u32,
    pub skills: Vec<SkillMetric>,
    pub daily_points: Vec<DailyPerformancePoint>,
    pub topic_progress: Vec<TopicProgressMetric>,
    pub interview_history: Vec<InterviewHistoryPoint>,
    pub current_week_avg: f64,
    pub previous_week_avg: f64,
}

#[async_trait]
pub trait AnalyticsRepository: Send + Sync {
    async fn aggregate_user_metrics(&self, user_id: &str) -> AppResult<AggregatedUserMetrics>;
}

#[derive(Clone)]
pub struct MongoAnalyticsRepository {
    answers: Collection<Document>,
    coding: Collection<Document>,
    interviews: Collection<Document>,
    question_progress: Collection<UserQuestionProgress>,
    questions: Collection<Question>,
    learning_progress: Collection<LearningProgress>,
}

impl MongoAnalyticsRepository {
    pub fn new(db: &Database) -> Self {
        Self {
            answers: db.collection::<Document>("answer_evaluations"),
            coding: db.collection::<Document>("coding_submissions"),
            interviews: db.collection::<Document>("mock_interviews"),
            question_progress: db.collection::<UserQuestionProgress>("user_question_progress"),
            questions: db.collection::<Question>("questions"),
            learning_progress: db.collection::<LearningProgress>("learning_progress"),
        }
    }
}

#[async_trait]
impl AnalyticsRepository for MongoAnalyticsRepository {
    async fn aggregate_user_metrics(&self, user_id: &str) -> AppResult<AggregatedUserMetrics> {
        // 1. MongoDB Aggregation Pipeline: Answer evaluations grouped by topic
        let topic_pipeline = vec![
            doc! { "$match": { "user_id": user_id } },
            doc! {
                "$group": {
                    "_id": "$topic",
                    "avg_score": { "$avg": "$overall_score" },
                    "attempts": { "$sum": 1 }
                }
            },
            doc! { "$sort": { "avg_score": -1 } },
        ];
        let topic_docs: Vec<Document> = self
            .answers
            .aggregate(topic_pipeline)
            .await?
            .try_collect()
            .await?;

        let mut total_answers = 0u64;
        let mut weighted_sum = 0.0f64;
        let mut skills = Vec::new();
        let mut topic_avg_map: HashMap<String, f64> = HashMap::new();

        for d in topic_docs {
            let skill = d.get_str("_id").unwrap_or("General").to_string();
            let avg = round1(d.get_f64("avg_score").unwrap_or(0.0));
            let attempts = d.get_i64("attempts").or_else(|_| d.get_i32("attempts").map(|v| v as i64)).unwrap_or(0) as u64;
            total_answers += attempts;
            weighted_sum += avg * (attempts as f64);
            topic_avg_map.insert(skill.clone(), avg);
            skills.push(SkillMetric {
                skill,
                average_score: avg,
                attempts,
                proficiency: classify_proficiency(avg).to_string(),
            });
        }

        let average_answer_score = if total_answers == 0 {
            0.0
        } else {
            round1(weighted_sum / total_answers as f64)
        };

        // 2. MongoDB Aggregation Pipeline: Coding submissions summary
        let coding_pipeline = vec![
            doc! { "$match": { "user_id": user_id } },
            doc! {
                "$group": {
                    "_id": null,
                    "total": { "$sum": 1 },
                    "accepted": {
                        "$sum": {
                            "$cond": [{ "$eq": ["$status", "accepted"] }, 1, 0]
                        }
                    },
                    "avg_time": { "$avg": "$execution_time_ms" }
                }
            },
        ];
        let coding_docs: Vec<Document> = self
            .coding
            .aggregate(coding_pipeline)
            .await?
            .try_collect()
            .await?;

        let coding = if let Some(d) = coding_docs.first() {
            let total = d.get_i64("total").or_else(|_| d.get_i32("total").map(|v| v as i64)).unwrap_or(0) as u64;
            let accepted = d.get_i64("accepted").or_else(|_| d.get_i32("accepted").map(|v| v as i64)).unwrap_or(0) as u64;
            let avg_time = round1(d.get_f64("avg_time").unwrap_or(0.0));
            let acc = if total == 0 {
                0.0
            } else {
                round1((accepted as f64 / total as f64) * 100.0)
            };
            CodingPerformanceSummary {
                total_submissions: total,
                accepted_submissions: accepted,
                accuracy_percentage: acc,
                average_execution_time_ms: avg_time,
            }
        } else {
            CodingPerformanceSummary {
                total_submissions: 0,
                accepted_submissions: 0,
                accuracy_percentage: 0.0,
                average_execution_time_ms: 0.0,
            }
        };

        // 3. MongoDB Aggregation Pipeline: Mock interviews average & history
        let interview_pipeline = vec![
            doc! { "$match": { "user_id": user_id, "status": "completed", "report": { "$ne": null } } },
            doc! { "$sort": { "started_at": -1 } },
            doc! { "$limit": 20 },
        ];
        let interview_docs: Vec<Document> = self
            .interviews
            .aggregate(interview_pipeline)
            .await?
            .try_collect()
            .await?;

        let mut interview_history = Vec::new();
        let mut interview_sum = 0u64;
        for d in interview_docs {
            if let Ok(session) = mongodb::bson::from_document::<MockInterviewSession>(d) {
                if let Some(report) = &session.report {
                    interview_sum += report.final_score as u64;
                    interview_history.push(InterviewHistoryPoint {
                        session_id: session.id_hex().unwrap_or_default(),
                        interview_type: format!("{:?}", session.interview_type),
                        job_role: session.job_role,
                        final_score: report.final_score,
                        date: session.started_at.format("%Y-%m-%d").to_string(),
                    });
                }
            }
        }
        let mock_interview_score = if interview_history.is_empty() {
            0.0
        } else {
            round1(interview_sum as f64 / interview_history.len() as f64)
        };

        // 4. Question bank completion & learning streak
        let total_questions_completed = self
            .question_progress
            .count_documents(doc! { "user_id": user_id, "is_completed": true })
            .await?;

        let learning_streak = self
            .learning_progress
            .find_one(doc! { "user_id": user_id })
            .await?
            .map(|p| p.current_streak_days)
            .unwrap_or(0);

        // 5. Daily answer trends (last 14 days for current vs previous week comparison)
        let now = Utc::now();
        let fourteen_days_ago = now - Duration::days(14);
        let seven_days_ago = now - Duration::days(7);

        let answer_cursor = self
            .answers
            .find(doc! { "user_id": user_id })
            .sort(doc! { "created_at": 1 })
            .await?;
        let answer_docs: Vec<Document> = answer_cursor.try_collect().await?;

        let mut daily_buckets: HashMap<String, (u64, u64)> = HashMap::new();
        let mut curr_sum = 0u64;
        let mut curr_cnt = 0u64;
        let mut prev_sum = 0u64;
        let mut prev_cnt = 0u64;

        for d in answer_docs {
            if let Ok(eval) = mongodb::bson::from_document::<AnswerEvaluation>(d) {
                let date_key = eval.created_at.format("%Y-%m-%d").to_string();
                let entry = daily_buckets.entry(date_key).or_insert((0, 0));
                entry.0 += eval.overall_score as u64;
                entry.1 += 1;

                if eval.created_at >= seven_days_ago {
                    curr_sum += eval.overall_score as u64;
                    curr_cnt += 1;
                } else if eval.created_at >= fourteen_days_ago {
                    prev_sum += eval.overall_score as u64;
                    prev_cnt += 1;
                }
            }
        }

        let mut daily_points: Vec<DailyPerformancePoint> = daily_buckets
            .into_iter()
            .map(|(date, (sum, count))| DailyPerformancePoint {
                date,
                average_score: round1(sum as f64 / count as f64),
                evaluations_count: count,
            })
            .collect();
        daily_points.sort_by(|a, b| a.date.cmp(&b.date));

        let current_week_avg = if curr_cnt == 0 {
            0.0
        } else {
            round1(curr_sum as f64 / curr_cnt as f64)
        };
        let previous_week_avg = if prev_cnt == 0 {
            0.0
        } else {
            round1(prev_sum as f64 / prev_cnt as f64)
        };

        // 6. Topic-wise progress
        let total_visible_q: Vec<Question> = self
            .questions
            .find(doc! {})
            .await?
            .try_collect()
            .await?;
        let mut topic_totals: HashMap<String, u64> = HashMap::new();
        for q in &total_visible_q {
            *topic_totals.entry(q.topic.clone()).or_insert(0) += 1;
        }
        let topic_progress: Vec<TopicProgressMetric> = topic_totals
            .into_iter()
            .map(|(topic, total)| TopicProgressMetric {
                average_score: *topic_avg_map.get(&topic).unwrap_or(&0.0),
                topic,
                completed: 0,
                total,
            })
            .collect();

        Ok(AggregatedUserMetrics {
            total_questions_attempted: total_answers + coding.total_submissions,
            total_questions_completed,
            average_answer_score,
            coding,
            mock_interview_score,
            learning_streak,
            skills,
            daily_points,
            topic_progress,
            interview_history,
            current_week_avg,
            previous_week_avg,
        })
    }
}

pub fn classify_proficiency(score: f64) -> &'static str {
    if score >= 80.0 {
        "Strong"
    } else if score >= 65.0 {
        "Intermediate"
    } else if score >= 50.0 {
        "Weak"
    } else {
        "Needs improvement"
    }
}

pub fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[allow(dead_code)]
fn _status_check(_s: SubmissionStatus, _c: CodingSubmission) {}
