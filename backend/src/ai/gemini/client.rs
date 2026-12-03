use async_trait::async_trait;

use crate::{
    ai::gemini::{
        types::{
            RawAtsAnalysisPayload, StructuredResumeParsePayload, ATS_GENERAL_PROMPT,
            ATS_JOB_MATCH_PROMPT, RESUME_PARSER_PROMPT,
        },
        GeminiClient,
    },
    errors::{AppError, AppResult},
};

#[async_trait]
pub trait AtsAiEngine: Send + Sync {
    async fn parse_structured_resume(
        &self,
        resume_text: &str,
    ) -> AppResult<StructuredResumeParsePayload>;

    async fn analyze_general_ats(&self, resume_text: &str) -> AppResult<RawAtsAnalysisPayload>;

    async fn analyze_job_specific_ats(
        &self,
        resume_text: &str,
        job_description: &str,
    ) -> AppResult<RawAtsAnalysisPayload>;
}

#[async_trait]
impl AtsAiEngine for GeminiClient {
    async fn parse_structured_resume(
        &self,
        resume_text: &str,
    ) -> AppResult<StructuredResumeParsePayload> {
        let prompt = RESUME_PARSER_PROMPT.replace("{{RESUME_TEXT}}", resume_text);
        let raw = self.generate_text(&prompt).await?;
        let cleaned = strip_fences(&raw);
        serde_json::from_str::<StructuredResumeParsePayload>(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini structured resume JSON: {e}"))
        })
    }

    async fn analyze_general_ats(&self, resume_text: &str) -> AppResult<RawAtsAnalysisPayload> {
        let prompt = ATS_GENERAL_PROMPT.replace("{{RESUME_TEXT}}", resume_text);
        let raw = self.generate_text(&prompt).await?;
        let cleaned = strip_fences(&raw);
        serde_json::from_str::<RawAtsAnalysisPayload>(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini general ATS JSON: {e}"))
        })
    }

    async fn analyze_job_specific_ats(
        &self,
        resume_text: &str,
        job_description: &str,
    ) -> AppResult<RawAtsAnalysisPayload> {
        let prompt = ATS_JOB_MATCH_PROMPT
            .replace("{{RESUME_TEXT}}", resume_text)
            .replace("{{JOB_DESCRIPTION}}", job_description);
        let raw = self.generate_text(&prompt).await?;
        let cleaned = strip_fences(&raw);
        serde_json::from_str::<RawAtsAnalysisPayload>(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini job ATS JSON: {e}"))
        })
    }
}

fn strip_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    let without_start = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .unwrap_or(trimmed)
        .trim();
    without_start
        .strip_suffix("```")
        .unwrap_or(without_start)
        .trim()
}
