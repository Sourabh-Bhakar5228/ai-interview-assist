import { env } from "@/lib/env";
import type {
  AnalyticsRecommendations,
  AnswerEvaluation,
  AtsReport,
  AtsResumeUploadResponse,
  AuthTokensResponse,
  CandidateProfile,
  CodeReviewFeedback,
  CodingLanguage,
  CodingProblem,
  CodingSubmission,
  DashboardAnalytics,
  Difficulty,
  HealthStatus,
  LearningPlan,
  LearningProgressOverview,
  MockInterviewSession,
  PaginatedResponse,
  PerformanceAnalytics,
  QuestionItem,
  ResumeHistoryItem,
  ResumeReport,
  ResumeUploadResult,
  RunCodeResult,
  TopicCategory,
  UserProfile,
} from "@/types";

function getStoredToken(): string | undefined {
  if (typeof window === "undefined") return undefined;
  return localStorage.getItem("interviewiq_token") ?? undefined;
}

async function request<T>(
  path: string,
  init?: RequestInit,
  tokenOverride?: string
): Promise<T> {
  const token = tokenOverride ?? getStoredToken();
  const isFormData = typeof FormData !== "undefined" && init?.body instanceof FormData;

  const headers: Record<string, string> = {
    ...(isFormData ? {} : { "Content-Type": "application/json" }),
    ...((init?.headers as Record<string, string>) ?? {}),
  };
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }

  const response = await fetch(`${env.apiUrl}${path}`, {
    ...init,
    headers,
    credentials: "include",
    cache: "no-store",
  });

  if (!response.ok) {
    let message = `Request failed (${response.status})`;
    try {
      const errBody = await response.json();
      if (errBody?.error?.message) {
        message = errBody.error.message;
      }
    } catch {
      // Ignore non-JSON error bodies
    }
    throw new Error(message);
  }

  return response.json() as Promise<T>;
}

export const api = {
  // Health
  getHealth: () => request<HealthStatus>("/health"),
  getReadiness: () => request<HealthStatus>("/health/ready"),

  // Auth & Profile
  register: (payload: {
    name: string;
    email: string;
    password: string;
    experience?: number;
    target_role?: string;
    skills?: string[];
  }) =>
    request<AuthTokensResponse>("/api/auth/register", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  login: (payload: { email: string; password: string }) =>
    request<AuthTokensResponse>("/api/auth/login", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  logout: (refresh_token?: string) =>
    request<{ success: boolean; message: string }>("/api/auth/logout", {
      method: "POST",
      body: JSON.stringify({ refresh_token }),
    }),
  getMe: (token?: string) => request<UserProfile>("/api/auth/me", undefined, token),
  updateProfile: (payload: {
    name?: string;
    experience?: number;
    target_role?: string;
    skills?: string[];
  }) =>
    request<UserProfile>("/api/users/profile", {
      method: "PATCH",
      body: JSON.stringify(payload),
    }),

  // Questions
  getQuestionCategories: () => request<TopicCategory[]>("/api/questions/categories"),
  getQuestions: (params?: {
    q?: string;
    topic?: string;
    difficulty?: Difficulty;
    page?: number;
    limit?: number;
  }) => {
    const sp = new URLSearchParams();
    if (params?.q) sp.set("q", params.q);
    if (params?.topic) sp.set("topic", params.topic);
    if (params?.difficulty) sp.set("difficulty", params.difficulty);
    if (params?.page) sp.set("page", String(params.page));
    if (params?.limit) sp.set("limit", String(params.limit));
    const qs = sp.toString();
    return request<PaginatedResponse<QuestionItem>>(`/api/questions${qs ? `?${qs}` : ""}`);
  },
  getQuestionById: (id: string) => request<QuestionItem>(`/api/questions/${id}`),
  generateQuestion: (payload: {
    topic: string;
    subtopic: string;
    difficulty: Difficulty;
    save?: boolean;
  }) =>
    request<QuestionItem>("/api/questions/generate", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  toggleBookmark: (id: string) =>
    request<{ question_id: string; is_bookmarked: boolean; is_completed: boolean }>(
      `/api/questions/${id}/bookmark`,
      { method: "POST" }
    ),
  toggleCompleteQuestion: (id: string) =>
    request<{ question_id: string; is_bookmarked: boolean; is_completed: boolean }>(
      `/api/questions/${id}/complete`,
      { method: "POST" }
    ),

  // Answer Evaluator
  evaluateAnswer: (payload: {
    question_id?: string;
    topic?: string;
    question_text?: string;
    user_answer: string;
    model?: string;
  }) =>
    request<AnswerEvaluation>("/api/answers/evaluate", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  getAnswerHistory: (page = 1, limit = 10) =>
    request<PaginatedResponse<AnswerEvaluation>>(
      `/api/answers/history?page=${page}&limit=${limit}`
    ),

  // Learning
  generateLearningPlan: (payload?: {
    level?: string;
    focus_topic?: string;
    force_regenerate?: boolean;
  }) =>
    request<LearningPlan>("/api/learning/plan", {
      method: "POST",
      body: JSON.stringify(payload ?? {}),
    }),
  getLearningProgress: () => request<LearningProgressOverview>("/api/learning/progress"),
  completeLearningTask: (payload: {
    plan_id?: string;
    task_id?: string;
    completed_topic?: string;
  }) =>
    request<LearningProgressOverview>("/api/learning/complete", {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  // Coding
  getCodingProblems: () => request<PaginatedResponse<CodingProblem>>("/api/coding/problems"),
  getCodingProblem: (id: string) => request<CodingProblem>(`/api/coding/problems/${id}`),
  runCode: (
    payload: { problem_id?: string; language: CodingLanguage; code: string; stdin?: string },
    token?: string
  ) =>
    request<RunCodeResult>(
      "/api/coding/run",
      { method: "POST", body: JSON.stringify(payload) },
      token
    ),
  submitCode: (
    payload: { problem_id: string; language: CodingLanguage; code: string },
    token?: string
  ) =>
    request<CodingSubmission>(
      "/api/coding/submit",
      { method: "POST", body: JSON.stringify(payload) },
      token
    ),
  reviewCode: (
    payload: {
      problem_id?: string;
      language: CodingLanguage;
      code: string;
      problem_statement?: string;
    },
    token?: string
  ) =>
    request<CodeReviewFeedback>(
      "/api/coding/review",
      { method: "POST", body: JSON.stringify(payload) },
      token
    ),

  // Mock Interview
  startMockInterview: (payload: {
    interview_type: string;
    job_role: string;
    experience_level: string;
    difficulty: Difficulty;
    mode?: string;
    duration_minutes?: number;
    max_questions?: number;
  }) =>
    request<MockInterviewSession>("/api/mock-interview/start", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  submitMockAnswer: (payload: { session_id: string; answer: string }) =>
    request<MockInterviewSession>("/api/mock-interview/answer", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  endMockInterview: (session_id: string) =>
    request<MockInterviewSession>("/api/mock-interview/end", {
      method: "POST",
      body: JSON.stringify({ session_id }),
    }),
  getMockHistory: (page = 1, limit = 10) =>
    request<PaginatedResponse<MockInterviewSession>>(
      `/api/mock-interview/history?page=${page}&limit=${limit}`
    ),

  // Resume & JD
  uploadResume: (file: File) => {
    const formData = new FormData();
    formData.append("file", file);
    return request<ResumeUploadResult>("/api/resume/upload", {
      method: "POST",
      body: formData,
    });
  },
  analyzeJd: (payload: { title: string; company?: string; job_description: string }) =>
    request<{ id: string; required_skills: string[]; preferred_skills: string[] }>(
      "/api/jd/analyze",
      { method: "POST", body: JSON.stringify(payload) }
    ),
  analyzeResume: (payload?: { resume_id?: string; jd_id?: string; job_description?: string }) =>
    request<ResumeReport>("/api/resume/analyze", {
      method: "POST",
      body: JSON.stringify(payload ?? {}),
    }),
  getResumeReport: () => request<ResumeReport>("/api/resume/report"),

  // Analytics
  getAnalyticsDashboard: (token?: string) =>
    request<DashboardAnalytics>("/api/analytics/dashboard", undefined, token),
  getAnalyticsPerformance: (token?: string) =>
    request<PerformanceAnalytics>("/api/analytics/performance", undefined, token),
  getAnalyticsRecommendations: (token?: string) =>
    request<AnalyticsRecommendations>("/api/analytics/recommendations", undefined, token),

  // Public & Authenticated ATS Workflow
  uploadResumeWithProgress: (
    file: File,
    onProgress?: (pct: number) => void
  ): Promise<AtsResumeUploadResponse> => {
    return new Promise((resolve, reject) => {
      const xhr = new XMLHttpRequest();
      xhr.open("POST", `${env.apiUrl}/api/resumes/upload`);
      const token = getStoredToken();
      if (token) {
        xhr.setRequestHeader("Authorization", `Bearer ${token}`);
      }
      xhr.upload.onprogress = (evt) => {
        if (evt.lengthComputable && onProgress) {
          onProgress(Math.round((evt.loaded / evt.total) * 100));
        }
      };
      xhr.onload = () => {
        try {
          const data = JSON.parse(xhr.responseText);
          if (xhr.status >= 200 && xhr.status < 300) {
            resolve(data as AtsResumeUploadResponse);
          } else {
            reject(new Error(data?.error?.message ?? `Upload failed (${xhr.status})`));
          }
        } catch {
          reject(new Error(`Upload failed (${xhr.status})`));
        }
      };
      xhr.onerror = () => reject(new Error("Network error during upload"));
      const formData = new FormData();
      formData.append("file", file);
      xhr.send(formData);
    });
  },
  analyzeGeneralAts: (resume_id: string, sessionToken?: string | null) =>
    request<AtsReport>("/api/ats/analyze/general", {
      method: "POST",
      headers: sessionToken ? { "x-session-token": sessionToken } : undefined,
      body: JSON.stringify({ resume_id }),
    }),
  analyzeJobSpecificAts: (
    payload: { resume_id: string; title?: string; company?: string; job_description: string },
    sessionToken?: string | null
  ) =>
    request<AtsReport>("/api/ats/analyze/job-specific", {
      method: "POST",
      headers: sessionToken ? { "x-session-token": sessionToken } : undefined,
      body: JSON.stringify(payload),
    }),
  getAtsReport: (id: string, sessionToken?: string | null) =>
    request<AtsReport>(`/api/ats/report/${id}`, {
      headers: sessionToken ? { "x-session-token": sessionToken } : undefined,
    }),
  claimTemporaryResume: (session_token: string) =>
    request<{
      claimed: boolean;
      resume_id: string;
      ats_report_id?: string | null;
      profile: CandidateProfile;
    }>("/api/resumes/claim", {
      method: "POST",
      body: JSON.stringify({ session_token }),
    }),
  getCandidateProfile: () => request<CandidateProfile>("/api/users/profile"),
  getResumeHistory: () => request<ResumeHistoryItem[]>("/api/resumes/history"),
};
