export type UserRole = "candidate" | "interviewer" | "admin";

export interface UserProfile {
  id: string;
  name: string;
  email: string;
  role: UserRole;
  is_verified: boolean;
  experience: number;
  target_role?: string | null;
  skills: string[];
  created_at: string;
  updated_at: string;
}

export interface AuthTokensResponse {
  access_token: string;
  refresh_token: string;
  token_type: string;
  expires_in: number;
  user: UserProfile;
}

export interface HealthStatus {
  status: "ok" | "ready" | "degraded" | string;
  service: string;
  environment?: string;
  version?: string;
  timestamp: string;
  uptime_seconds?: number;
  dependencies?: {
    mongodb: { status: string; error?: string };
    redis: { status: string; error?: string };
  };
}

export type Difficulty = "easy" | "medium" | "hard";

export interface TopicCategory {
  topic: string;
  subtopics: string[];
}

export interface QuestionItem {
  id: string;
  title: string;
  topic: string;
  subtopic: string;
  difficulty: Difficulty;
  question: string;
  simple_explanation: string;
  interview_ready_answer: string;
  real_world_example: string;
  code_example: string;
  common_mistakes: string[];
  follow_up_questions: string[];
  tags: string[];
  is_ai_generated: boolean;
  is_bookmarked: boolean;
  is_completed: boolean;
  created_at: string;
}

export interface PaginatedResponse<T> {
  items: T[];
  total: number;
  page: number;
  limit: number;
  total_pages: number;
}

export interface CriterionScores {
  technical_accuracy: number;
  conceptual_understanding: number;
  explanation_clarity: number;
  completeness: number;
  real_world_relevance: number;
  interview_communication_quality: number;
}

export interface AnswerEvaluation {
  id: string;
  topic: string;
  question_text: string;
  user_answer: string;
  model_used: string;
  overall_score: number;
  criterion_scores: CriterionScores;
  correctness_analysis: string;
  missing_concepts: string[];
  incorrect_statements: string[];
  improved_interview_ready_answer: string;
  simple_explanation: string;
  real_world_example: string;
  code_example?: string | null;
  follow_up_questions: string[];
  recommended_topics: string[];
  created_at: string;
}

export interface DailyStudyTask {
  task_id: string;
  title: string;
  topic: string;
  subtopic: string;
  task_type: string;
  level: string;
  description: string;
  estimated_minutes: number;
  completed: boolean;
}

export interface LearningPlan {
  id: string;
  plan_date: string;
  level: string;
  target_role?: string | null;
  focus_topics: string[];
  tasks: DailyStudyTask[];
  revision_reminders: string[];
  reused_existing: boolean;
}

export interface LearningProgressOverview {
  current_streak_days: number;
  longest_streak_days: number;
  last_active_date?: string | null;
  completed_topics: string[];
  total_tasks_completed: number;
  today_tasks_completed: number;
  today_tasks_total: number;
}

export type CodingLanguage = "javascript" | "typescript" | "python" | "rust";

export interface SampleTestCase {
  input: string;
  expected_output: string;
  is_sample: boolean;
}

export interface CodingProblem {
  id: string;
  title: string;
  slug: string;
  difficulty: Difficulty;
  topic: string;
  statement: string;
  constraints: string[];
  starter_code: Record<string, string>;
  sample_test_cases: SampleTestCase[];
  time_limit_ms: number;
  memory_limit_mb: number;
}

export interface TestCaseResult {
  index: number;
  passed: boolean;
  input: string;
  expected_output: string;
  actual_output: string;
  stderr: string;
  execution_time_ms: number;
}

export interface RunCodeResult {
  stdout: string;
  stderr: string;
  exit_code: number;
  timed_out: boolean;
  execution_time_ms: number;
  test_results: TestCaseResult[];
}

export interface CodeReviewFeedback {
  logic_analysis: string;
  correctness: string;
  readability_score: number;
  time_complexity: string;
  space_complexity: string;
  edge_cases: string[];
  optimizations: string[];
  overall_summary: string;
}

export interface CodingSubmission {
  id: string;
  problem_id: string;
  language: CodingLanguage;
  status: string;
  passed_count: number;
  total_count: number;
  execution_time_ms: number;
  test_results: TestCaseResult[];
  created_at: string;
}

export interface MockInterviewSession {
  id: string;
  interview_type: string;
  job_role: string;
  experience_level: string;
  difficulty: Difficulty;
  mode: string;
  status: string;
  remaining_seconds: number;
  current_question_index: number;
  max_questions: number;
  current_question?: string | null;
  transcript: {
    turn_index: number;
    question: string;
    answer?: string | null;
    score?: number | null;
    feedback?: string | null;
  }[];
  report?: {
    final_score: number;
    strengths: string[];
    weaknesses: string[];
    recommended_revision_topics: string[];
    summary: string;
  } | null;
  started_at: string;
}

export interface ResumeUploadResult {
  id: string;
  original_filename: string;
  file_type: string;
  file_size_bytes: number;
  extracted_text_preview: string;
  parsed_skills: string[];
  parsed_experience: string[];
  parsed_projects: { name: string; description: string; technologies: string[] }[];
}

export interface ResumeReport {
  id: string;
  match_score: number;
  resume_strengths: string[];
  missing_skills: string[];
  skill_gaps: string[];
  experience_questions: string[];
  project_questions: string[];
  technical_questions: string[];
  hr_questions: string[];
  preparation_roadmap: string[];
}

export interface SkillMetric {
  skill: string;
  average_score: number;
  attempts: number;
  proficiency: string;
}

export interface DashboardAnalytics {
  total_questions_attempted: number;
  total_questions_completed: number;
  average_answer_score: number;
  coding_accuracy: number;
  mock_interview_score: number;
  learning_streak: number;
  strongest_skills: SkillMetric[];
  weakest_skills: SkillMetric[];
  weekly_improvement: number;
  interview_readiness_score: number;
}

export interface DailyPerformancePoint {
  date: string;
  average_score: number;
  evaluations_count: number;
}

export interface PerformanceAnalytics {
  answer_quality_trends: DailyPerformancePoint[];
  topic_progress: { topic: string; completed: number; total: number; average_score: number }[];
  coding_performance: {
    total_submissions: number;
    accepted_submissions: number;
    accuracy_percentage: number;
    average_execution_time_ms: number;
  };
  mock_interview_history: {
    session_id: string;
    interview_type: string;
    job_role: string;
    final_score: number;
    date: string;
  }[];
}

export interface AnalyticsRecommendations {
  skill_assessments: SkillMetric[];
  recommended_activities: string[];
  summary: string;
}

export interface AtsResumeUploadResponse {
  resume_id: string;
  session_token?: string | null;
  original_filename: string;
  file_type: "pdf" | "docx";
  file_size_bytes: number;
  candidate_name?: string | null;
  candidate_email?: string | null;
  candidate_phone?: string | null;
  skills: string[];
  experience: string[];
  projects: { name: string; description: string; technologies: string[] }[];
  education: string[];
  extracted_text_preview: string;
  expires_at?: string | null;
  created_at: string;
}

export interface AtsReport {
  id: string;
  resume_id: string;
  mode: "general" | "job_specific";
  overall_score: number;
  keyword_match_score: number;
  skills_match_score: number;
  experience_relevance_score: number;
  formatting_score: number;
  matched_keywords: string[];
  missing_keywords: string[];
  strengths: string[];
  weaknesses: string[];
  formatting_issues: string[];
  recommendations: string[];
  disclaimer: string;
  model_used: string;
  prompt_version: string;
  deduplicated: boolean;
  created_at: string;
}

export interface CandidateProfile {
  user_id: string;
  name: string;
  email: string;
  phone?: string | null;
  experience: string[];
  technical_skills: string[];
  education: string[];
  projects: { name: string; description: string; technologies: string[] }[];
  target_job_role?: string | null;
  latest_resume_id?: string | null;
  latest_ats_report_id?: string | null;
  updated_at: string;
}

export interface ResumeHistoryItem {
  resume: AtsResumeUploadResponse;
  latest_report?: AtsReport | null;
}
