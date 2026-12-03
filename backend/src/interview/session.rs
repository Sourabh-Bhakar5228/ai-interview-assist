use chrono::Utc;

use crate::{
    errors::{AppError, AppResult},
    models::{InterviewStatus, MockInterviewSession},
};

/// Verify ownership, active status, and timer expiration for an interview session.
pub fn ensure_session_active(session: &mut MockInterviewSession, user_id: &str) -> AppResult<bool> {
    if session.user_id != user_id {
        return Err(AppError::Forbidden(
            "You do not have access to this interview session".to_string(),
        ));
    }

    if session.status != InterviewStatus::InProgress {
        return Err(AppError::Conflict(
            "Interview session has already ended".to_string(),
        ));
    }

    if Utc::now() > session.expires_at {
        session.status = InterviewStatus::TimedOut;
        session.ended_at = Some(Utc::now());
        return Ok(false);
    }

    Ok(true)
}
