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
  difficulty: "easy" | "medium" | "hard";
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
  status: "accepted" | "wrong_answer" | "runtime_error" | "time_limit_exceeded" | "compilation_error";
  passed_count: number;
  total_count: number;
  execution_time_ms: number;
  test_results: TestCaseResult[];
  created_at: string;
}
