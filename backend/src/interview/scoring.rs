use crate::models::TranscriptTurn;

/// Compute deterministic overall interview score (0-100) from answered turns.
pub fn compute_final_interview_score(transcript: &[TranscriptTurn]) -> u8 {
    let scores: Vec<u64> = transcript
        .iter()
        .filter_map(|t| t.score.map(|s| s as u64))
        .collect();

    if scores.is_empty() {
        return 0;
    }

    let sum: u64 = scores.iter().sum();
    ((sum as f64 / scores.len() as f64).round() as u64).min(100) as u8
}
