pub mod ats_evaluator;

use async_trait::async_trait;
use serde::Deserialize;

use crate::{
    ai::{
        gemini::GeminiClient,
        prompts::{build_answer_evaluation_prompt, build_code_review_prompt},
    },
    errors::{AppError, AppResult},
    models::{CodeReviewFeedback, CriterionScores},
};

#[derive(Debug, Clone, Deserialize)]
pub struct RawCriterionScores {
    pub technical_accuracy: f64,
    pub conceptual_understanding: f64,
    pub explanation_clarity: f64,
    pub completeness: f64,
    pub real_world_relevance: f64,
    pub interview_communication_quality: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawAnswerEvaluationPayload {
    #[serde(default)]
    pub overall_score: Option<f64>,
    pub criterion_scores: RawCriterionScores,
    pub correctness_analysis: String,
    #[serde(default)]
    pub missing_concepts: Vec<String>,
    #[serde(default)]
    pub incorrect_statements: Vec<String>,
    pub improved_interview_ready_answer: String,
    pub simple_explanation: String,
    pub real_world_example: String,
    #[serde(default)]
    pub code_example: Option<String>,
    #[serde(default)]
    pub follow_up_questions: Vec<String>,
    #[serde(default)]
    pub recommended_topics: Vec<String>,
    #[serde(default)]
    pub communication_issues: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ValidatedAnswerEvaluation {
    pub overall_score: u8,
    pub criterion_scores: CriterionScores,
    pub correctness_analysis: String,
    pub missing_concepts: Vec<String>,
    pub incorrect_statements: Vec<String>,
    pub improved_interview_ready_answer: String,
    pub simple_explanation: String,
    pub real_world_example: String,
    pub code_example: Option<String>,
    pub follow_up_questions: Vec<String>,
    pub recommended_topics: Vec<String>,
    pub communication_issues: Vec<String>,
}

/// Validate AI-generated evaluation output and recompute the weighted overall score server-side.
pub fn validate_ai_evaluation(
    raw: RawAnswerEvaluationPayload,
) -> AppResult<ValidatedAnswerEvaluation> {
    let criterion_scores = CriterionScores {
        technical_accuracy: validate_score("technical_accuracy", raw.criterion_scores.technical_accuracy)?,
        conceptual_understanding: validate_score(
            "conceptual_understanding",
            raw.criterion_scores.conceptual_understanding,
        )?,
        explanation_clarity: validate_score(
            "explanation_clarity",
            raw.criterion_scores.explanation_clarity,
        )?,
        completeness: validate_score("completeness", raw.criterion_scores.completeness)?,
        real_world_relevance: validate_score(
            "real_world_relevance",
            raw.criterion_scores.real_world_relevance,
        )?,
        interview_communication_quality: validate_score(
            "interview_communication_quality",
            raw.criterion_scores.interview_communication_quality,
        )?,
    };

    let correctness_analysis = require_non_empty("correctness_analysis", &raw.correctness_analysis)?;
    let improved_interview_ready_answer = require_non_empty(
        "improved_interview_ready_answer",
        &raw.improved_interview_ready_answer,
    )?;
    let simple_explanation = require_non_empty("simple_explanation", &raw.simple_explanation)?;
    let real_world_example = require_non_empty("real_world_example", &raw.real_world_example)?;

    // Never trust AI overall_score blindly: recompute deterministically from criterion scores.
    let overall_score = criterion_scores.compute_weighted_overall();

    Ok(ValidatedAnswerEvaluation {
        overall_score,
        criterion_scores,
        correctness_analysis,
        missing_concepts: clean_vec(raw.missing_concepts),
        incorrect_statements: clean_vec(raw.incorrect_statements),
        improved_interview_ready_answer,
        simple_explanation,
        real_world_example,
        code_example: raw
            .code_example
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && s != "null"),
        follow_up_questions: clean_vec(raw.follow_up_questions),
        recommended_topics: clean_vec(raw.recommended_topics),
        communication_issues: clean_vec(raw.communication_issues),
    })
}

fn validate_score(field: &str, value: f64) -> AppResult<u8> {
    if !value.is_finite() || !(0.0..=100.0).contains(&value) {
        return Err(AppError::ExternalService(format!(
            "AI returned out-of-range score for {field}: {value}"
        )));
    }
    Ok(value.round() as u8)
}

fn require_non_empty(field: &str, value: &str) -> AppResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::ExternalService(format!(
            "AI returned empty required field: {field}"
        )));
    }
    Ok(trimmed.to_string())
}

fn clean_vec(items: Vec<String>) -> Vec<String> {
    items
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

#[async_trait]
pub trait AnswerEvaluator: Send + Sync {
    async fn evaluate_answer(
        &self,
        topic: &str,
        question: &str,
        user_answer: &str,
        recent_weaknesses: &[String],
        model_override: Option<&str>,
    ) -> AppResult<RawAnswerEvaluationPayload>;
}

#[async_trait]
impl AnswerEvaluator for GeminiClient {
    async fn evaluate_answer(
        &self,
        topic: &str,
        question: &str,
        user_answer: &str,
        recent_weaknesses: &[String],
        model_override: Option<&str>,
    ) -> AppResult<RawAnswerEvaluationPayload> {
        let prompt =
            build_answer_evaluation_prompt(topic, question, user_answer, recent_weaknesses);
        let raw = self.generate_text_with_model(&prompt, model_override).await?;
        let trimmed = raw.trim();
        let cleaned = trimmed
            .strip_prefix("```json")
            .or_else(|| trimmed.strip_prefix("```"))
            .unwrap_or(trimmed)
            .trim();
        let cleaned = cleaned.strip_suffix("```").unwrap_or(cleaned).trim();

        serde_json::from_str::<RawAnswerEvaluationPayload>(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini evaluation JSON: {e}"))
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawCodeReviewPayload {
    pub logic_analysis: String,
    pub correctness: String,
    pub readability_score: f64,
    pub time_complexity: String,
    pub space_complexity: String,
    #[serde(default)]
    pub edge_cases: Vec<String>,
    #[serde(default)]
    pub optimizations: Vec<String>,
    pub overall_summary: String,
}

pub fn validate_code_review(raw: RawCodeReviewPayload) -> AppResult<CodeReviewFeedback> {
    let readability_score = validate_score("readability_score", raw.readability_score)?;
    Ok(CodeReviewFeedback {
        logic_analysis: require_non_empty("logic_analysis", &raw.logic_analysis)?,
        correctness: require_non_empty("correctness", &raw.correctness)?,
        readability_score,
        time_complexity: require_non_empty("time_complexity", &raw.time_complexity)?,
        space_complexity: require_non_empty("space_complexity", &raw.space_complexity)?,
        edge_cases: clean_vec(raw.edge_cases),
        optimizations: clean_vec(raw.optimizations),
        overall_summary: require_non_empty("overall_summary", &raw.overall_summary)?,
    })
}

#[async_trait]
pub trait CodeReviewer: Send + Sync {
    async fn review_code(
        &self,
        language: &str,
        problem_statement: &str,
        code: &str,
    ) -> AppResult<CodeReviewFeedback>;
}

#[async_trait]
impl CodeReviewer for GeminiClient {
    async fn review_code(
        &self,
        language: &str,
        problem_statement: &str,
        code: &str,
    ) -> AppResult<CodeReviewFeedback> {
        let prompt = build_code_review_prompt(language, problem_statement, code);
        let raw = self.generate_text(&prompt).await?;
        let trimmed = raw.trim();
        let cleaned = trimmed
            .strip_prefix("```json")
            .or_else(|| trimmed.strip_prefix("```"))
            .unwrap_or(trimmed)
            .trim();
        let cleaned = cleaned.strip_suffix("```").unwrap_or(cleaned).trim();

        let parsed = serde_json::from_str::<RawCodeReviewPayload>(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini code review JSON: {e}"))
        })?;
        validate_code_review(parsed)
    }
}
