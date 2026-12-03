use crate::{
    ai::gemini::types::RawAtsAnalysisPayload,
    errors::{AppError, AppResult},
};

pub const ATS_DISCLAIMER: &str =
    "Estimated ATS compatibility score for preparation purposes only; not a guaranteed score from any company's proprietary ATS.";

#[derive(Debug, Clone)]
pub struct ValidatedAtsResult {
    pub overall_score: u8,
    pub keyword_match_score: u8,
    pub skills_match_score: u8,
    pub experience_relevance_score: u8,
    pub formatting_score: u8,
    pub matched_keywords: Vec<String>,
    pub missing_keywords: Vec<String>,
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    pub formatting_issues: Vec<String>,
    pub recommendations: Vec<String>,
    pub disclaimer: String,
}

/// Validate AI-generated ATS scores and recompute overall compatibility score server-side.
pub fn validate_ats_output(raw: RawAtsAnalysisPayload) -> AppResult<ValidatedAtsResult> {
    let keyword_match_score = validate_pct("keyword_match_score", raw.keyword_match_score)?;
    let skills_match_score = validate_pct("skills_match_score", raw.skills_match_score)?;
    let experience_relevance_score =
        validate_pct("experience_relevance_score", raw.experience_relevance_score)?;
    let formatting_score = validate_pct("formatting_score", raw.formatting_score)?;

    let overall = ((keyword_match_score as f64) * 0.30
        + (skills_match_score as f64) * 0.30
        + (experience_relevance_score as f64) * 0.25
        + (formatting_score as f64) * 0.15)
        .round()
        .clamp(0.0, 100.0) as u8;

    Ok(ValidatedAtsResult {
        overall_score: overall,
        keyword_match_score,
        skills_match_score,
        experience_relevance_score,
        formatting_score,
        matched_keywords: clean_vec(raw.matched_keywords),
        missing_keywords: clean_vec(raw.missing_keywords),
        strengths: clean_vec(raw.strengths),
        weaknesses: clean_vec(raw.weaknesses),
        formatting_issues: clean_vec(raw.formatting_issues),
        recommendations: clean_vec(raw.recommendations),
        disclaimer: ATS_DISCLAIMER.to_string(),
    })
}

fn validate_pct(field: &str, value: f64) -> AppResult<u8> {
    if !value.is_finite() || !(0.0..=100.0).contains(&value) {
        return Err(AppError::ExternalService(format!(
            "AI returned out-of-range ATS score for {field}: {value}"
        )));
    }
    Ok(value.round() as u8)
}

fn clean_vec(items: Vec<String>) -> Vec<String> {
    items
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}
