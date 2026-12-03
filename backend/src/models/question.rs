use chrono::{DateTime, Utc};
use mongodb::bson::oid::ObjectId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Question {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub title: String,
    pub topic: String,
    pub subtopic: String,
    pub difficulty: Difficulty,
    pub question: String,
    pub simple_explanation: String,
    pub interview_ready_answer: String,
    pub real_world_example: String,
    pub code_example: String,
    pub common_mistakes: Vec<String>,
    pub follow_up_questions: Vec<String>,
    pub tags: Vec<String>,
    /// `None` for curated global questions; `Some(user_id)` for user-specific questions.
    pub created_by: Option<String>,
    pub is_ai_generated: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Question {
    pub fn id_hex(&self) -> Option<String> {
        self.id.map(|oid| oid.to_hex())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserQuestionProgress {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    pub user_id: String,
    pub question_id: String,
    pub is_bookmarked: bool,
    pub is_completed: bool,
    pub completed_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TopicCategory {
    pub topic: &'static str,
    pub subtopics: &'static [&'static str],
}

/// Canonical InterviewIQ topic & subtopic taxonomy.
pub const QUESTION_CATEGORIES: &[TopicCategory] = &[
    TopicCategory {
        topic: "JavaScript",
        subtopics: &[
            "Fundamentals",
            "Closures",
            "Hoisting",
            "Event Loop",
            "Promises",
            "Async/Await",
            "Prototypes",
            "Advanced JavaScript",
        ],
    },
    TopicCategory {
        topic: "React",
        subtopics: &[
            "Components",
            "Hooks",
            "Context API",
            "Redux",
            "Performance",
            "React Architecture",
        ],
    },
    TopicCategory {
        topic: "Node.js",
        subtopics: &[
            "Event Loop",
            "Streams",
            "Middleware",
            "REST APIs",
            "Authentication",
            "Performance",
        ],
    },
    TopicCategory {
        topic: "TypeScript",
        subtopics: &["Type System", "Generics", "Utility Types", "Type Narrowing"],
    },
    TopicCategory {
        topic: "Next.js",
        subtopics: &["App Router", "Server Components", "SSR & SSG", "Caching"],
    },
    TopicCategory {
        topic: "MongoDB",
        subtopics: &["Data Modeling", "Indexes", "Aggregation Pipeline", "Transactions"],
    },
    TopicCategory {
        topic: "SQL",
        subtopics: &["Joins", "Window Functions", "Query Optimization", "Normalization"],
    },
    TopicCategory {
        topic: "PostgreSQL",
        subtopics: &["MVCC & Locking", "Indexing (B-Tree/GIN)", "EXPLAIN ANALYZE", "JSONB"],
    },
    TopicCategory {
        topic: "Rust",
        subtopics: &["Ownership & Borrowing", "Lifetimes", "Async & Tokio", "Traits & Generics"],
    },
    TopicCategory {
        topic: "DSA",
        subtopics: &["Arrays & Hashing", "Trees & Graphs", "Dynamic Programming", "Sliding Window"],
    },
    TopicCategory {
        topic: "System Design",
        subtopics: &["Load Balancing", "Caching", "Sharding", "Event-Driven Architecture"],
    },
    TopicCategory {
        topic: "Docker",
        subtopics: &["Images & Layers", "Multi-stage Builds", "Networking", "Docker Compose"],
    },
    TopicCategory {
        topic: "AWS",
        subtopics: &["EC2 & ECS", "S3 & CloudFront", "IAM & Security", "Lambda & API Gateway"],
    },
    TopicCategory {
        topic: "Linux",
        subtopics: &["Processes & Signals", "Networking", "File Permissions", "Systemd & Logs"],
    },
];
