use std::sync::Arc;

use chrono::Utc;
use validator::Validate;

use crate::{
    ai::evaluators::CodeReviewer,
    coding::{CodeSandbox, ExecutionLimits},
    errors::{AppError, AppResult},
    models::{CodeReviewFeedback, CodingSubmission, SubmissionStatus, TestCaseResult},
    repositories::CodingRepository,
    schemas::coding::{
        CodingProblemResponse, PaginatedProblemsResponse, PaginatedSubmissionsResponse,
        ProblemListQuery, ReviewCodeRequest, RunCodeRequest, RunCodeResponse,
        SubmissionListQuery, SubmissionResponse, SubmitCodeRequest,
    },
};

#[derive(Clone)]
pub struct CodingService {
    repo: Arc<dyn CodingRepository>,
    sandbox: Arc<dyn CodeSandbox>,
    reviewer: Arc<dyn CodeReviewer>,
}

impl CodingService {
    pub fn new(
        repo: Arc<dyn CodingRepository>,
        sandbox: Arc<dyn CodeSandbox>,
        reviewer: Arc<dyn CodeReviewer>,
    ) -> Self {
        Self {
            repo,
            sandbox,
            reviewer,
        }
    }

    pub async fn list_problems(
        &self,
        query: ProblemListQuery,
    ) -> AppResult<PaginatedProblemsResponse> {
        let page = query.page.unwrap_or(1).max(1);
        let limit = query.limit.unwrap_or(20).clamp(1, 100);

        let (problems, total) = self
            .repo
            .list_problems(query.difficulty, query.topic.as_deref(), page, limit)
            .await?;

        let total_pages = if total == 0 { 0 } else { total.div_ceil(limit) };

        Ok(PaginatedProblemsResponse {
            items: problems
                .into_iter()
                .map(CodingProblemResponse::from)
                .collect(),
            total,
            page,
            limit,
            total_pages,
        })
    }

    pub async fn get_problem(&self, id: &str) -> AppResult<CodingProblemResponse> {
        let problem = self
            .repo
            .find_problem_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Coding problem not found".to_string()))?;

        Ok(CodingProblemResponse::from(problem))
    }

    pub async fn run_code(&self, req: RunCodeRequest) -> AppResult<RunCodeResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        if let Some(custom_stdin) = req.stdin {
            let output = self
                .sandbox
                .execute(
                    req.language,
                    &req.code,
                    &custom_stdin,
                    ExecutionLimits::default(),
                )
                .await?;

            return Ok(RunCodeResponse {
                stdout: output.stdout,
                stderr: output.stderr,
                exit_code: output.exit_code,
                timed_out: output.timed_out,
                execution_time_ms: output.execution_time_ms,
                test_results: vec![],
            });
        }

        let problem_id = req.problem_id.ok_or_else(|| {
            AppError::Validation("Provide either stdin or problem_id to run sample tests".to_string())
        })?;

        let problem = self
            .repo
            .find_problem_by_id(&problem_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Coding problem not found".to_string()))?;

        let limits = ExecutionLimits {
            time_limit_ms: problem.time_limit_ms,
            memory_limit_mb: problem.memory_limit_mb,
        };

        let sample_cases: Vec<_> = problem
            .test_cases
            .into_iter()
            .filter(|tc| tc.is_sample)
            .collect();

        let mut test_results = Vec::with_capacity(sample_cases.len());
        let mut total_time = 0u64;
        let mut last_stdout = String::new();
        let mut last_stderr = String::new();
        let mut last_exit = 0;
        let mut any_timeout = false;

        for (idx, tc) in sample_cases.into_iter().enumerate() {
            let out = self
                .sandbox
                .execute(req.language, &req.code, &tc.input, limits)
                .await?;

            total_time += out.execution_time_ms;
            any_timeout |= out.timed_out;
            last_stdout = out.stdout.clone();
            last_stderr = out.stderr.clone();
            last_exit = out.exit_code;

            let passed = !out.timed_out
                && out.exit_code == 0
                && normalize_output(&out.stdout) == normalize_output(&tc.expected_output);

            test_results.push(TestCaseResult {
                index: idx,
                passed,
                input: tc.input,
                expected_output: tc.expected_output,
                actual_output: out.stdout.trim().to_string(),
                stderr: out.stderr,
                execution_time_ms: out.execution_time_ms,
            });
        }

        Ok(RunCodeResponse {
            stdout: last_stdout,
            stderr: last_stderr,
            exit_code: last_exit,
            timed_out: any_timeout,
            execution_time_ms: total_time,
            test_results,
        })
    }

    pub async fn submit_code(
        &self,
        user_id: &str,
        req: SubmitCodeRequest,
    ) -> AppResult<SubmissionResponse> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let problem = self
            .repo
            .find_problem_by_id(&req.problem_id)
            .await?
            .ok_or_else(|| AppError::NotFound("Coding problem not found".to_string()))?;

        let limits = ExecutionLimits {
            time_limit_ms: problem.time_limit_ms,
            memory_limit_mb: problem.memory_limit_mb,
        };

        let total_count = problem.test_cases.len();
        let mut passed_count = 0usize;
        let mut total_time_ms = 0u64;
        let mut test_results = Vec::with_capacity(total_count);
        let mut status = SubmissionStatus::Accepted;

        for (idx, tc) in problem.test_cases.iter().enumerate() {
            let out = self
                .sandbox
                .execute(req.language, &req.code, &tc.input, limits)
                .await?;

            total_time_ms += out.execution_time_ms;
            let actual_trimmed = normalize_output(&out.stdout);
            let expected_trimmed = normalize_output(&tc.expected_output);

            let passed = !out.timed_out && out.exit_code == 0 && actual_trimmed == expected_trimmed;

            if passed {
                passed_count += 1;
            } else if status == SubmissionStatus::Accepted {
                if out.timed_out {
                    status = SubmissionStatus::TimeLimitExceeded;
                } else if out.exit_code != 0 {
                    status = SubmissionStatus::RuntimeError;
                } else {
                    status = SubmissionStatus::WrongAnswer;
                }
            }

            test_results.push(TestCaseResult {
                index: idx,
                passed,
                input: if tc.is_sample {
                    tc.input.clone()
                } else {
                    "[hidden]".to_string()
                },
                expected_output: if tc.is_sample {
                    tc.expected_output.clone()
                } else {
                    "[hidden]".to_string()
                },
                actual_output: if tc.is_sample {
                    out.stdout.trim().to_string()
                } else {
                    "[hidden]".to_string()
                },
                stderr: out.stderr,
                execution_time_ms: out.execution_time_ms,
            });
        }

        let submission = CodingSubmission {
            id: None,
            user_id: user_id.to_string(),
            problem_id: problem.id_hex().unwrap_or(req.problem_id),
            language: req.language,
            code: req.code,
            status,
            passed_count,
            total_count,
            execution_time_ms: total_time_ms,
            memory_limit_mb: problem.memory_limit_mb,
            test_results,
            ai_review: None,
            created_at: Utc::now(),
        };

        let saved = self.repo.create_submission(submission).await?;
        Ok(SubmissionResponse::from(saved))
    }

    pub async fn list_submissions(
        &self,
        user_id: &str,
        query: SubmissionListQuery,
    ) -> AppResult<PaginatedSubmissionsResponse> {
        let page = query.page.unwrap_or(1).max(1);
        let limit = query.limit.unwrap_or(20).clamp(1, 100);

        let (items, total) = self
            .repo
            .list_submissions(user_id, query.problem_id.as_deref(), page, limit)
            .await?;

        let total_pages = if total == 0 { 0 } else { total.div_ceil(limit) };

        Ok(PaginatedSubmissionsResponse {
            items: items.into_iter().map(SubmissionResponse::from).collect(),
            total,
            page,
            limit,
            total_pages,
        })
    }

    pub async fn review_code(&self, req: ReviewCodeRequest) -> AppResult<CodeReviewFeedback> {
        req.validate()
            .map_err(|e| AppError::Validation(e.to_string()))?;

        let statement = if let Some(pid) = &req.problem_id {
            let p = self
                .repo
                .find_problem_by_id(pid)
                .await?
                .ok_or_else(|| AppError::NotFound("Coding problem not found".to_string()))?;
            p.statement
        } else {
            req.problem_statement
                .unwrap_or_else(|| "General algorithm implementation".to_string())
        };

        self.reviewer
            .review_code(req.language.as_str(), &statement, &req.code)
            .await
    }
}

fn normalize_output(raw: &str) -> String {
    raw.replace("\r\n", "\n").trim().to_string()
}
