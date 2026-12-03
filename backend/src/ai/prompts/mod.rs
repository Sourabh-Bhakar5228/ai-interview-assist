use crate::models::Difficulty;

/// Build a structured prompt instructing Gemini to output a complete JSON interview question.
pub fn build_question_generation_prompt(
    topic: &str,
    subtopic: &str,
    difficulty: Difficulty,
    focus: Option<&str>,
) -> String {
    let diff_str = match difficulty {
        Difficulty::Easy => "easy",
        Difficulty::Medium => "medium",
        Difficulty::Hard => "hard",
    };

    let focus_line = focus
        .map(|f| format!("Additional focus area: {f}\n"))
        .unwrap_or_default();

    format!(
        r#"You are a senior technical interviewer creating a high-signal interview question for InterviewIQ.
Topic: {topic}
Subtopic: {subtopic}
Difficulty: {diff_str}
{focus_line}
Return ONLY valid JSON (no markdown fences, no commentary) with this exact schema:
{{
  "title": "Concise question title",
  "topic": "{topic}",
  "subtopic": "{subtopic}",
  "difficulty": "{diff_str}",
  "question": "Clear, realistic interview question prompt",
  "simple_explanation": "Intuitive beginner-friendly explanation",
  "interview_ready_answer": "Structured, senior-level verbal answer",
  "real_world_example": "Practical production scenario",
  "code_example": "Clean, runnable code snippet",
  "common_mistakes": ["Mistake 1", "Mistake 2"],
  "follow_up_questions": ["Follow-up 1", "Follow-up 2"],
  "tags": ["tag1", "tag2", "tag3"]
}}"#
    )
}

/// Build a structured prompt instructing Gemini to evaluate a candidate's interview answer.
pub fn build_answer_evaluation_prompt(
    topic: &str,
    question: &str,
    user_answer: &str,
    recent_weaknesses: &[String],
) -> String {
    let history_context = if recent_weaknesses.is_empty() {
        String::new()
    } else {
        format!(
            "\nCandidate's recent recurring weak areas (check if repeated): {}\n",
            recent_weaknesses.join(", ")
        )
    };

    format!(
        r#"You are a strict, constructive senior technical interviewer for InterviewIQ.
Evaluate the candidate's answer on a 0-100 scale across all 6 criteria.
Topic: {topic}
Question: {question}
Candidate Answer: {user_answer}
{history_context}
Return ONLY valid JSON (no markdown fences, no commentary) with this exact schema:
{{
  "overall_score": 0,
  "criterion_scores": {{
    "technical_accuracy": 0,
    "conceptual_understanding": 0,
    "explanation_clarity": 0,
    "completeness": 0,
    "real_world_relevance": 0,
    "interview_communication_quality": 0
  }},
  "correctness_analysis": "Detailed analysis of what was right and wrong",
  "missing_concepts": ["Missing concept 1"],
  "incorrect_statements": ["Incorrect statement 1"],
  "improved_interview_ready_answer": "Polished senior-level verbal answer",
  "simple_explanation": "Clear intuitive explanation",
  "real_world_example": "Practical production scenario",
  "code_example": "Relevant code snippet or null",
  "follow_up_questions": ["Follow-up question 1"],
  "recommended_topics": ["Topic 1"],
  "communication_issues": ["e.g., Lacked structure or skipped trade-offs"]
}}"#
    )
}

/// Build a structured prompt instructing Gemini to generate a personalized daily study plan.
pub fn build_learning_plan_prompt(
    level: crate::models::LearningLevel,
    target_role: Option<&str>,
    skills: &[String],
    weak_topics: &[String],
    focus_topic: Option<&str>,
) -> String {
    let level_str = match level {
        crate::models::LearningLevel::Beginner => "beginner",
        crate::models::LearningLevel::Intermediate => "intermediate",
        crate::models::LearningLevel::Advanced => "advanced",
    };

    let role_str = target_role.unwrap_or("Software Engineer");
    let skills_str = if skills.is_empty() {
        "General full-stack".to_string()
    } else {
        skills.join(", ")
    };
    let weak_str = if weak_topics.is_empty() {
        "None identified yet".to_string()
    } else {
        weak_topics.join(", ")
    };
    let focus_line = focus_topic
        .map(|f| format!("Requested focus topic: {f}\n"))
        .unwrap_or_default();

    format!(
        r#"You are an AI interview coach for InterviewIQ.
Generate a personalized daily study plan for a {level_str}-level candidate targeting: {role_str}.
Current skills: {skills_str}
Weak topics from prior evaluations: {weak_str}
{focus_line}
Include a balanced mix of concept review, practical examples, interview questions, coding exercises, and revision.
Return ONLY valid JSON (no markdown fences) with this exact schema:
{{
  "focus_topics": ["Topic 1", "Topic 2"],
  "revision_reminders": ["Reminder 1"],
  "tasks": [
    {{
      "title": "Task title",
      "topic": "JavaScript",
      "subtopic": "Closures",
      "task_type": "concept",
      "description": "What to study and practice",
      "estimated_minutes": 20
    }}
  ]
}}
Allowed task_type values: "concept", "example", "question", "coding", "revision"."#
    )
}

/// Build a structured prompt instructing Gemini to perform an engineering code review.
pub fn build_code_review_prompt(
    language: &str,
    problem_statement: &str,
    code: &str,
) -> String {
    format!(
        r#"You are a senior staff engineer conducting a coding interview review for InterviewIQ.
Language: {language}
Problem: {problem_statement}
Candidate Code:
```
{code}
```
Return ONLY valid JSON (no markdown fences) with this exact schema:
{{
  "logic_analysis": "Step-by-step analysis of the algorithm and logic",
  "correctness": "Assessment of correctness and potential bugs",
  "readability_score": 0,
  "time_complexity": "Big-O time complexity with brief justification",
  "space_complexity": "Big-O space complexity with brief justification",
  "edge_cases": ["Edge case 1", "Edge case 2"],
  "optimizations": ["Optimization 1"],
  "overall_summary": "Concise interview feedback summary"
}}"#
    )
}

pub fn build_mock_interview_opening_prompt(
    interview_type: &str,
    job_role: &str,
    experience_level: &str,
    difficulty: &str,
    company: Option<&str>,
    skills: &[String],
    weak_areas: &[String],
) -> String {
    let company_line = company
        .map(|c| format!("Target company style: {c}\n"))
        .unwrap_or_default();
    let skills_str = if skills.is_empty() {
        "General".to_string()
    } else {
        skills.join(", ")
    };
    let weak_str = if weak_areas.is_empty() {
        "None".to_string()
    } else {
        weak_areas.join(", ")
    };

    format!(
        r#"You are conducting a realistic {interview_type} interview for InterviewIQ.
Job role: {job_role}
Experience level: {experience_level}
Difficulty: {difficulty}
{company_line}Candidate skills: {skills_str}
Prior weak areas: {weak_str}

Return ONLY valid JSON (no markdown fences):
{{
  "question": "Your opening interview question"
}}"#
    )
}

pub fn build_mock_interview_turn_prompt(
    job_role: &str,
    difficulty: &str,
    transcript_summary: &str,
    latest_question: &str,
    latest_answer: &str,
    should_ask_follow_up: bool,
) -> String {
    let follow_up_instruction = if should_ask_follow_up {
        "Generate a relevant follow-up or next question building on the candidate's answer."
    } else {
        "Set follow_up_question to null because this was the final question."
    };

    format!(
        r#"You are a senior interviewer evaluating a candidate for {job_role} ({difficulty}).
Prior transcript:
{transcript_summary}

Current Question: {latest_question}
Candidate Answer: {latest_answer}

{follow_up_instruction}
Return ONLY valid JSON (no markdown fences):
{{
  "score": 0,
  "feedback": "Concise constructive feedback on the answer",
  "follow_up_question": "Next question or null"
}}"#
    )
}

pub fn build_mock_interview_report_prompt(
    job_role: &str,
    transcript_summary: &str,
    final_score: u8,
) -> String {
    format!(
        r#"You are summarizing a completed mock interview for {job_role}.
Computed overall score: {final_score}/100.
Transcript:
{transcript_summary}

Return ONLY valid JSON (no markdown fences):
{{
  "strengths": ["Strength 1"],
  "weaknesses": ["Weakness 1"],
  "recommended_revision_topics": ["Topic 1"],
  "summary": "Overall interview performance summary"
}}"#
    )
}

pub fn build_resume_parse_prompt(resume_text: &str) -> String {
    format!(
        r#"Extract structured skills, experience, and projects from this resume text.
Resume:
{resume_text}

Return ONLY valid JSON (no markdown fences):
{{
  "parsed_skills": ["Skill 1", "Skill 2"],
  "parsed_experience": ["Role / Company / Impact summary"],
  "parsed_projects": [
    {{
      "name": "Project name",
      "description": "Concise summary",
      "technologies": ["Tech 1"]
    }}
  ]
}}"#
    )
}

pub fn build_jd_parse_prompt(title: &str, company: Option<&str>, raw_text: &str) -> String {
    let company_str = company.unwrap_or("Unspecified");
    format!(
        r#"Analyze this job description for {title} at {company_str}.
Job Description:
{raw_text}

Return ONLY valid JSON (no markdown fences):
{{
  "required_skills": ["Skill 1"],
  "preferred_skills": ["Skill 2"],
  "key_responsibilities": ["Responsibility 1"]
}}"#
    )
}

pub fn build_resume_comparison_prompt(
    resume_text: &str,
    jd_text: Option<&str>,
    focus: Option<&str>,
) -> String {
    let jd_section = jd_text
        .map(|jd| format!("Job Description:\n{jd}\n"))
        .unwrap_or_else(|| "Job Description: General senior software engineering role\n".to_string());
    let focus_section = focus
        .map(|f| format!("Additional focus: {f}\n"))
        .unwrap_or_default();

    format!(
        r#"You are an expert technical recruiter and interview coach for InterviewIQ.
Compare the candidate resume against the job description and generate a comprehensive preparation report.
Resume:
{resume_text}
{jd_section}{focus_section}
Return ONLY valid JSON (no markdown fences):
{{
  "match_score": 0,
  "resume_strengths": ["Strength 1"],
  "missing_skills": ["Missing skill 1"],
  "skill_gaps": ["Skill gap explanation"],
  "experience_questions": ["Experience question 1"],
  "project_questions": ["Project deep-dive question 1"],
  "technical_questions": ["Technical question 1"],
  "hr_questions": ["HR question 1"],
  "preparation_roadmap": ["Step 1"]
}}"#
    )
}

pub fn build_analytics_recommendations_prompt(
    skills_summary: &str,
    coding_accuracy: f64,
    mock_interview_score: f64,
    learning_streak: u32,
) -> String {
    format!(
        r#"You are a senior interview coach for InterviewIQ.
Based strictly on the candidate's real performance metrics:
Skills: {skills_summary}
Coding accuracy: {coding_accuracy}%
Mock interview average: {mock_interview_score}/100
Learning streak: {learning_streak} days

Return ONLY valid JSON (no markdown fences):
{{
  "recommended_activities": ["Actionable next activity 1", "Actionable next activity 2"],
  "summary": "Concise coaching summary"
}}"#
    )
}
