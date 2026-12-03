import { env } from "@/lib/env";
import type {
  CodeReviewFeedback,
  CodingLanguage,
  CodingProblem,
  CodingSubmission,
  HealthStatus,
  RunCodeResult,
} from "@/types";

async function request<T>(path: string, init?: RequestInit, token?: string): Promise<T> {
  const headers: Record<string, string> = {
    "Content-Type": "application/json",
    ...((init?.headers as Record<string, string>) ?? {}),
  };
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }

  const response = await fetch(`${env.apiUrl}${path}`, {
    ...init,
    headers,
    cache: "no-store",
  });

  if (!response.ok) {
    throw new Error(`API error (${response.status}): ${response.statusText}`);
  }

  return response.json() as Promise<T>;
}

export const api = {
  getHealth: () => request<HealthStatus>("/health"),
  getReadiness: () => request<HealthStatus>("/health/ready"),

  getCodingProblems: () =>
    request<{ items: CodingProblem[]; total: number }>("/api/coding/problems"),
  getCodingProblem: (id: string) =>
    request<CodingProblem>(`/api/coding/problems/${id}`),
  runCode: (
    payload: { problem_id?: string; language: CodingLanguage; code: string; stdin?: string },
    token?: string
  ) =>
    request<RunCodeResult>("/api/coding/run", { method: "POST", body: JSON.stringify(payload) }, token),
  submitCode: (
    payload: { problem_id: string; language: CodingLanguage; code: string },
    token?: string
  ) =>
    request<CodingSubmission>("/api/coding/submit", { method: "POST", body: JSON.stringify(payload) }, token),
  reviewCode: (
    payload: { problem_id?: string; language: CodingLanguage; code: string; problem_statement?: string },
    token?: string
  ) =>
    request<CodeReviewFeedback>("/api/coding/review", { method: "POST", body: JSON.stringify(payload) }, token),
};
