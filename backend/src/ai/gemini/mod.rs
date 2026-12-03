pub mod client;
pub mod types;

pub use client::AtsAiEngine;
pub use types::{
    RawAtsAnalysisPayload, StructuredResumeParsePayload, ATS_PROMPT_VERSION,
};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::{
    ai::prompts::{
        build_analytics_recommendations_prompt, build_jd_parse_prompt,
        build_learning_plan_prompt, build_mock_interview_opening_prompt,
        build_mock_interview_report_prompt, build_mock_interview_turn_prompt,
        build_question_generation_prompt, build_resume_comparison_prompt,
        build_resume_parse_prompt,
    },
    errors::{AppError, AppResult},
    models::{Difficulty, InterviewReport, LearningLevel, ParsedProject, StudyTaskType},
};

#[derive(Debug, Clone, Deserialize)]
pub struct GeneratedQuestionPayload {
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
}

#[async_trait]
pub trait QuestionGenerator: Send + Sync {
    async fn generate_question(
        &self,
        topic: &str,
        subtopic: &str,
        difficulty: Difficulty,
        focus: Option<&str>,
    ) -> AppResult<GeneratedQuestionPayload>;
}

/// Server-side Google Gemini API client.
#[derive(Clone)]
pub struct GeminiClient {
    http: reqwest::Client,
    api_key: String,
    model: String,
}

#[derive(Debug, Serialize)]
struct GenerateContentRequest<'a> {
    contents: Vec<Content<'a>>,
}

#[derive(Debug, Serialize)]
struct Content<'a> {
    parts: Vec<Part<'a>>,
}

#[derive(Debug, Serialize)]
struct Part<'a> {
    text: &'a str,
}

#[derive(Debug, Deserialize)]
struct GenerateContentResponse {
    candidates: Option<Vec<Candidate>>,
}

#[derive(Debug, Deserialize)]
struct Candidate {
    content: Option<CandidateContent>,
}

#[derive(Debug, Deserialize)]
struct CandidateContent {
    parts: Option<Vec<CandidatePart>>,
}

#[derive(Debug, Deserialize)]
struct CandidatePart {
    text: Option<String>,
}

impl GeminiClient {
    pub fn new(http: reqwest::Client, api_key: String, model: String) -> Self {
        Self {
            http,
            api_key,
            model,
        }
    }

    pub async fn generate_text(&self, prompt: &str) -> AppResult<String> {
        self.generate_text_with_model(prompt, None).await
    }

    pub async fn generate_text_with_model(
        &self,
        prompt: &str,
        model_override: Option<&str>,
    ) -> AppResult<String> {
        if self.api_key.trim().is_empty() {
            return Err(AppError::Config(
                "GEMINI_API_KEY is not configured".to_string(),
            ));
        }

        let model = model_override
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .unwrap_or(&self.model);

        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
        );

        let payload = GenerateContentRequest {
            contents: vec![Content {
                parts: vec![Part { text: prompt }],
            }],
        };

        let response = self
            .http
            .post(&url)
            .header("x-goog-api-key", &self.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| AppError::ExternalService(format!("Gemini request failed: {e}")))?;

        if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(AppError::TooManyRequests(
                "AI evaluation rate limit reached. Please retry shortly.".to_string(),
            ));
        }

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(AppError::ExternalService(format!(
                "Gemini API returned {status}: {body}"
            )));
        }

        let parsed: GenerateContentResponse = response
            .json()
            .await
            .map_err(|e| AppError::ExternalService(format!("Invalid Gemini response: {e}")))?;

        let text = parsed
            .candidates
            .and_then(|mut c| c.pop())
            .and_then(|c| c.content)
            .and_then(|c| c.parts)
            .and_then(|mut p| p.pop())
            .and_then(|p| p.text)
            .unwrap_or_default();

        Ok(text)
    }
}

#[async_trait]
impl QuestionGenerator for GeminiClient {
    async fn generate_question(
        &self,
        topic: &str,
        subtopic: &str,
        difficulty: Difficulty,
        focus: Option<&str>,
    ) -> AppResult<GeneratedQuestionPayload> {
        let prompt = build_question_generation_prompt(topic, subtopic, difficulty, focus);
        let raw = self.generate_text(&prompt).await?;
        let cleaned = strip_json_fences(&raw);

        serde_json::from_str::<GeneratedQuestionPayload>(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini question JSON: {e}"))
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct GeneratedStudyTaskPayload {
    pub title: String,
    pub topic: String,
    pub subtopic: String,
    pub task_type: StudyTaskType,
    pub description: String,
    pub estimated_minutes: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GeneratedLearningPlanPayload {
    pub focus_topics: Vec<String>,
    #[serde(default)]
    pub revision_reminders: Vec<String>,
    pub tasks: Vec<GeneratedStudyTaskPayload>,
}

#[async_trait]
pub trait LearningPlanGenerator: Send + Sync {
    async fn generate_daily_plan(
        &self,
        level: LearningLevel,
        target_role: Option<&str>,
        skills: &[String],
        weak_topics: &[String],
        focus_topic: Option<&str>,
    ) -> AppResult<GeneratedLearningPlanPayload>;
}

#[async_trait]
impl LearningPlanGenerator for GeminiClient {
    async fn generate_daily_plan(
        &self,
        level: LearningLevel,
        target_role: Option<&str>,
        skills: &[String],
        weak_topics: &[String],
        focus_topic: Option<&str>,
    ) -> AppResult<GeneratedLearningPlanPayload> {
        let prompt =
            build_learning_plan_prompt(level, target_role, skills, weak_topics, focus_topic);
        let raw = self.generate_text(&prompt).await?;
        let cleaned = strip_json_fences(&raw);

        serde_json::from_str::<GeneratedLearningPlanPayload>(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini learning plan JSON: {e}"))
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
struct OpeningQuestionPayload {
    question: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InterviewTurnEvaluation {
    pub score: f64,
    pub feedback: String,
    pub follow_up_question: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct FinalReportPayload {
    #[serde(default)]
    strengths: Vec<String>,
    #[serde(default)]
    weaknesses: Vec<String>,
    #[serde(default)]
    recommended_revision_topics: Vec<String>,
    summary: String,
}

#[async_trait]
pub trait MockInterviewer: Send + Sync {
    async fn generate_opening_question(
        &self,
        interview_type: &str,
        job_role: &str,
        experience_level: &str,
        difficulty: &str,
        company: Option<&str>,
        skills: &[String],
        weak_areas: &[String],
    ) -> AppResult<String>;

    async fn evaluate_turn(
        &self,
        job_role: &str,
        difficulty: &str,
        transcript_summary: &str,
        latest_question: &str,
        latest_answer: &str,
        should_ask_follow_up: bool,
    ) -> AppResult<(u8, String, Option<String>)>;

    async fn generate_final_report(
        &self,
        job_role: &str,
        transcript_summary: &str,
        final_score: u8,
    ) -> AppResult<InterviewReport>;
}

#[async_trait]
impl MockInterviewer for GeminiClient {
    async fn generate_opening_question(
        &self,
        interview_type: &str,
        job_role: &str,
        experience_level: &str,
        difficulty: &str,
        company: Option<&str>,
        skills: &[String],
        weak_areas: &[String],
    ) -> AppResult<String> {
        let prompt = build_mock_interview_opening_prompt(
            interview_type,
            job_role,
            experience_level,
            difficulty,
            company,
            skills,
            weak_areas,
        );
        let raw = self.generate_text(&prompt).await?;
        let cleaned = strip_json_fences(&raw);
        let parsed: OpeningQuestionPayload = serde_json::from_str(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini opening question: {e}"))
        })?;
        Ok(parsed.question)
    }

    async fn evaluate_turn(
        &self,
        job_role: &str,
        difficulty: &str,
        transcript_summary: &str,
        latest_question: &str,
        latest_answer: &str,
        should_ask_follow_up: bool,
    ) -> AppResult<(u8, String, Option<String>)> {
        let prompt = build_mock_interview_turn_prompt(
            job_role,
            difficulty,
            transcript_summary,
            latest_question,
            latest_answer,
            should_ask_follow_up,
        );
        let raw = self.generate_text(&prompt).await?;
        let cleaned = strip_json_fences(&raw);
        let parsed: InterviewTurnEvaluation = serde_json::from_str(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini interview turn: {e}"))
        })?;
        let clamped = if parsed.score.is_finite() {
            parsed.score.round().clamp(0.0, 100.0) as u8
        } else {
            return Err(AppError::ExternalService(
                "AI returned non-finite interview score".to_string(),
            ));
        };
        Ok((clamped, parsed.feedback, parsed.follow_up_question))
    }

    async fn generate_final_report(
        &self,
        job_role: &str,
        transcript_summary: &str,
        final_score: u8,
    ) -> AppResult<InterviewReport> {
        let prompt = build_mock_interview_report_prompt(job_role, transcript_summary, final_score);
        let raw = self.generate_text(&prompt).await?;
        let cleaned = strip_json_fences(&raw);
        let parsed: FinalReportPayload = serde_json::from_str(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini final report: {e}"))
        })?;
        Ok(InterviewReport {
            final_score,
            strengths: parsed.strengths,
            weaknesses: parsed.weaknesses,
            recommended_revision_topics: parsed.recommended_revision_topics,
            summary: parsed.summary,
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParsedResumePayload {
    #[serde(default)]
    pub parsed_skills: Vec<String>,
    #[serde(default)]
    pub parsed_experience: Vec<String>,
    #[serde(default)]
    pub parsed_projects: Vec<ParsedProject>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParsedJdPayload {
    #[serde(default)]
    pub required_skills: Vec<String>,
    #[serde(default)]
    pub preferred_skills: Vec<String>,
    #[serde(default)]
    pub key_responsibilities: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResumeComparisonPayload {
    pub match_score: f64,
    #[serde(default)]
    pub resume_strengths: Vec<String>,
    #[serde(default)]
    pub missing_skills: Vec<String>,
    #[serde(default)]
    pub skill_gaps: Vec<String>,
    #[serde(default)]
    pub experience_questions: Vec<String>,
    #[serde(default)]
    pub project_questions: Vec<String>,
    #[serde(default)]
    pub technical_questions: Vec<String>,
    #[serde(default)]
    pub hr_questions: Vec<String>,
    #[serde(default)]
    pub preparation_roadmap: Vec<String>,
}

#[async_trait]
pub trait ResumeAnalyzer: Send + Sync {
    async fn parse_resume(&self, resume_text: &str) -> AppResult<ParsedResumePayload>;
    async fn parse_jd(
        &self,
        title: &str,
        company: Option<&str>,
        raw_text: &str,
    ) -> AppResult<ParsedJdPayload>;
    async fn compare_and_generate_report(
        &self,
        resume_text: &str,
        jd_text: Option<&str>,
        focus: Option<&str>,
    ) -> AppResult<ResumeComparisonPayload>;
}

#[async_trait]
impl ResumeAnalyzer for GeminiClient {
    async fn parse_resume(&self, resume_text: &str) -> AppResult<ParsedResumePayload> {
        let prompt = build_resume_parse_prompt(resume_text);
        let raw = self.generate_text(&prompt).await?;
        let cleaned = strip_json_fences(&raw);
        serde_json::from_str::<ParsedResumePayload>(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini resume JSON: {e}"))
        })
    }

    async fn parse_jd(
        &self,
        title: &str,
        company: Option<&str>,
        raw_text: &str,
    ) -> AppResult<ParsedJdPayload> {
        let prompt = build_jd_parse_prompt(title, company, raw_text);
        let raw = self.generate_text(&prompt).await?;
        let cleaned = strip_json_fences(&raw);
        serde_json::from_str::<ParsedJdPayload>(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini JD JSON: {e}"))
        })
    }

    async fn compare_and_generate_report(
        &self,
        resume_text: &str,
        jd_text: Option<&str>,
        focus: Option<&str>,
    ) -> AppResult<ResumeComparisonPayload> {
        let prompt = build_resume_comparison_prompt(resume_text, jd_text, focus);
        let raw = self.generate_text(&prompt).await?;
        let cleaned = strip_json_fences(&raw);
        serde_json::from_str::<ResumeComparisonPayload>(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini resume report JSON: {e}"))
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnalyticsAdvicePayload {
    #[serde(default)]
    pub recommended_activities: Vec<String>,
    pub summary: String,
}

#[async_trait]
pub trait AnalyticsAdvisor: Send + Sync {
    async fn generate_recommendations(
        &self,
        skills_summary: &str,
        coding_accuracy: f64,
        mock_interview_score: f64,
        learning_streak: u32,
    ) -> AppResult<AnalyticsAdvicePayload>;
}

#[async_trait]
impl AnalyticsAdvisor for GeminiClient {
    async fn generate_recommendations(
        &self,
        skills_summary: &str,
        coding_accuracy: f64,
        mock_interview_score: f64,
        learning_streak: u32,
    ) -> AppResult<AnalyticsAdvicePayload> {
        let prompt = build_analytics_recommendations_prompt(
            skills_summary,
            coding_accuracy,
            mock_interview_score,
            learning_streak,
        );
        let raw = self.generate_text(&prompt).await?;
        let cleaned = strip_json_fences(&raw);
        serde_json::from_str::<AnalyticsAdvicePayload>(cleaned).map_err(|e| {
            AppError::ExternalService(format!("Failed to parse Gemini analytics advice: {e}"))
        })
    }
}

fn strip_json_fences(raw: &str) -> &str {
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
