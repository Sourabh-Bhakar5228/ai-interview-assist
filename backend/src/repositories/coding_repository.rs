use std::collections::HashMap;

use async_trait::async_trait;
use chrono::Utc;
use futures_util::TryStreamExt;
use mongodb::{
    bson::{doc, oid::ObjectId, to_bson},
    options::IndexOptions,
    Collection, Database, IndexModel,
};

use crate::{
    errors::{AppError, AppResult},
    models::{CodingProblem, CodingSubmission, Difficulty, TestCase},
};

#[async_trait]
pub trait CodingRepository: Send + Sync {
    async fn list_problems(
        &self,
        difficulty: Option<Difficulty>,
        topic: Option<&str>,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<CodingProblem>, u64)>;
    async fn find_problem_by_id(&self, id: &str) -> AppResult<Option<CodingProblem>>;
    async fn create_submission(&self, submission: CodingSubmission) -> AppResult<CodingSubmission>;
    async fn list_submissions(
        &self,
        user_id: &str,
        problem_id: Option<&str>,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<CodingSubmission>, u64)>;
}

#[derive(Clone)]
pub struct MongoCodingRepository {
    problems: Collection<CodingProblem>,
    submissions: Collection<CodingSubmission>,
}

impl MongoCodingRepository {
    pub fn new(db: &Database) -> Self {
        Self {
            problems: db.collection::<CodingProblem>("coding_problems"),
            submissions: db.collection::<CodingSubmission>("coding_submissions"),
        }
    }

    pub async fn ensure_indexes_and_seed(&self) -> AppResult<()> {
        let slug_idx = IndexModel::builder()
            .keys(doc! { "slug": 1 })
            .options(IndexOptions::builder().unique(true).build())
            .build();
        let diff_idx = IndexModel::builder().keys(doc! { "difficulty": 1 }).build();
        self.problems.create_indexes([slug_idx, diff_idx]).await?;

        let sub_user_idx = IndexModel::builder()
            .keys(doc! { "user_id": 1, "created_at": -1 })
            .build();
        let sub_prob_idx = IndexModel::builder()
            .keys(doc! { "user_id": 1, "problem_id": 1 })
            .build();
        self.submissions
            .create_indexes([sub_user_idx, sub_prob_idx])
            .await?;

        self.seed_default_problems_if_empty().await?;
        Ok(())
    }

    async fn seed_default_problems_if_empty(&self) -> AppResult<()> {
        let count = self.problems.count_documents(doc! {}).await?;
        if count > 0 {
            return Ok(());
        }

        let now = Utc::now();
        let two_sum_starter = HashMap::from([
            (
                "javascript".to_string(),
                "const fs = require('fs');\nconst input = fs.readFileSync(0, 'utf8').trim().split('\\n');\n// Print indices as space-separated values\n".to_string(),
            ),
            (
                "typescript".to_string(),
                "import * as fs from 'fs';\nconst input: string[] = fs.readFileSync(0, 'utf8').trim().split('\\n');\n".to_string(),
            ),
            (
                "python".to_string(),
                "import sys\ndata = sys.stdin.read().strip().splitlines()\n".to_string(),
            ),
            (
                "rust".to_string(),
                "use std::io::{self, Read};\nfn main() {\n    let mut s = String::new();\n    io::stdin().read_to_string(&mut s).unwrap();\n}\n".to_string(),
            ),
        ]);

        let two_sum = CodingProblem {
            id: None,
            title: "Two Sum".to_string(),
            slug: "two-sum".to_string(),
            difficulty: Difficulty::Easy,
            topic: "DSA".to_string(),
            statement: "Given an array of integers (first line space-separated) and a target integer (second line), print the 0-based indices of the two numbers that add up to target.".to_string(),
            constraints: vec![
                "2 <= nums.length <= 10^4".to_string(),
                "Exactly one valid answer exists.".to_string(),
            ],
            starter_code: two_sum_starter,
            test_cases: vec![
                TestCase {
                    input: "2 7 11 15\n9".to_string(),
                    expected_output: "0 1".to_string(),
                    is_sample: true,
                },
                TestCase {
                    input: "3 2 4\n6".to_string(),
                    expected_output: "1 2".to_string(),
                    is_sample: true,
                },
                TestCase {
                    input: "3 3\n6".to_string(),
                    expected_output: "0 1".to_string(),
                    is_sample: false,
                },
            ],
            time_limit_ms: 3000,
            memory_limit_mb: 128,
            created_at: now,
        };

        self.problems.insert_one(two_sum).await?;
        Ok(())
    }
}

#[async_trait]
impl CodingRepository for MongoCodingRepository {
    async fn list_problems(
        &self,
        difficulty: Option<Difficulty>,
        topic: Option<&str>,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<CodingProblem>, u64)> {
        let mut query = doc! {};
        if let Some(d) = difficulty {
            let d_bson = to_bson(&d)
                .map_err(|e| AppError::Internal(format!("Difficulty serialization error: {e}")))?;
            query.insert("difficulty", d_bson);
        }
        if let Some(t) = topic.filter(|s| !s.trim().is_empty()) {
            query.insert("topic", t.trim());
        }

        let total = self.problems.count_documents(query.clone()).await?;
        let skip = page.saturating_sub(1) * limit;

        let cursor = self
            .problems
            .find(query)
            .sort(doc! { "created_at": -1 })
            .skip(skip)
            .limit(limit as i64)
            .await?;

        let items: Vec<CodingProblem> = cursor.try_collect().await?;
        Ok((items, total))
    }

    async fn find_problem_by_id(&self, id: &str) -> AppResult<Option<CodingProblem>> {
        let oid = ObjectId::parse_str(id)
            .map_err(|_| AppError::BadRequest("Invalid problem ID format".to_string()))?;
        let problem = self.problems.find_one(doc! { "_id": oid }).await?;
        Ok(problem)
    }

    async fn create_submission(&self, mut submission: CodingSubmission) -> AppResult<CodingSubmission> {
        let res = self.submissions.insert_one(&submission).await?;
        submission.id = res.inserted_id.as_object_id();
        Ok(submission)
    }

    async fn list_submissions(
        &self,
        user_id: &str,
        problem_id: Option<&str>,
        page: u64,
        limit: u64,
    ) -> AppResult<(Vec<CodingSubmission>, u64)> {
        let mut query = doc! { "user_id": user_id };
        if let Some(pid) = problem_id.filter(|s| !s.trim().is_empty()) {
            query.insert("problem_id", pid.trim());
        }

        let total = self.submissions.count_documents(query.clone()).await?;
        let skip = page.saturating_sub(1) * limit;

        let cursor = self
            .submissions
            .find(query)
            .sort(doc! { "created_at": -1 })
            .skip(skip)
            .limit(limit as i64)
            .await?;

        let items: Vec<CodingSubmission> = cursor.try_collect().await?;
        Ok((items, total))
    }
}
