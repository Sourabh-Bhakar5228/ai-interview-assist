use chrono::{DateTime, NaiveDate, Utc};
use mongodb::bson::oid::ObjectId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LearningLevel {
    #[default]
    Beginner,
    Intermediate,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudyTaskType {
    Concept,
    Example,
    Question,
    Coding,
    Revision,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyStudyTask {
    pub task_id: String,
    pub title: String,
    pub topic: String,
    pub subtopic: String,
    pub task_type: StudyTaskType,
    pub level: LearningLevel,
    pub description: String,
    pub estimated_minutes: u32,
    pub completed: bool,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearningPlan {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub user_id: String,
    /// ISO date string `YYYY-MM-DD` for daily plan deduplication.
    pub plan_date: String,
    pub level: LearningLevel,
    pub target_role: Option<String>,
    pub focus_topics: Vec<String>,
    pub tasks: Vec<DailyStudyTask>,
    pub revision_reminders: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl LearningPlan {
    pub fn id_hex(&self) -> Option<String> {
        self.id.map(|oid| oid.to_hex())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearningProgress {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub user_id: String,
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
    /// ISO date string `YYYY-MM-DD` of last completed learning activity.
    pub last_active_date: Option<String>,
    pub completed_topics: Vec<String>,
    pub total_tasks_completed: u64,
    pub updated_at: DateTime<Utc>,
}

impl LearningProgress {
    pub fn record_activity(&mut self, today: NaiveDate) {
        let today_str = today.format("%Y-%m-%d").to_string();
        match &self.last_active_date {
            None => {
                self.current_streak_days = 1;
                self.longest_streak_days = self.longest_streak_days.max(1);
                self.last_active_date = Some(today_str);
            }
            Some(last_str) if last_str == &today_str => {
                // Already active today; streak unchanged
            }
            Some(last_str) => {
                if let Ok(last_date) = NaiveDate::parse_from_str(last_str, "%Y-%m-%d") {
                    let diff = (today - last_date).num_days();
                    if diff == 1 {
                        self.current_streak_days += 1;
                    } else if diff > 1 {
                        self.current_streak_days = 1;
                    }
                } else {
                    self.current_streak_days = 1;
                }
                self.longest_streak_days =
                    self.longest_streak_days.max(self.current_streak_days);
                self.last_active_date = Some(today_str);
            }
        }
        self.updated_at = Utc::now();
    }
}
