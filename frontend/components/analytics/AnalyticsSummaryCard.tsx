"use client";

import { useEffect, useState } from "react";
import { api } from "@/services/api";
import type {
  AnalyticsRecommendations,
  DashboardAnalytics,
  PerformanceAnalytics,
} from "@/types";

export function AnalyticsSummaryCard() {
  const [dashboard, setDashboard] = useState<DashboardAnalytics | null>(null);
  const [performance, setPerformance] = useState<PerformanceAnalytics | null>(null);
  const [recommendations, setRecommendations] = useState<AnalyticsRecommendations | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const token =
      typeof window !== "undefined" ? localStorage.getItem("interviewiq_token") ?? undefined : undefined;
    if (!token) return;

    Promise.all([
      api.getAnalyticsDashboard(token),
      api.getAnalyticsPerformance(token),
      api.getAnalyticsRecommendations(token),
    ])
      .then(([d, p, r]) => {
        setDashboard(d);
        setPerformance(p);
        setRecommendations(r);
      })
      .catch((err) => {
        setError(err instanceof Error ? err.message : "Failed to load analytics");
      });
  }, []);

  const trends = performance?.answer_quality_trends ?? [];
  const skills = recommendations?.skill_assessments ?? dashboard?.strongest_skills ?? [];

  return (
    <div className="space-y-6">
      {error && (
        <div className="rounded-lg border border-rose-500/40 bg-rose-950/60 p-3 text-xs text-rose-200">
          {error}
        </div>
      )}

      {/* Top KPI Grid */}
      <div className="grid grid-cols-2 gap-4 md:grid-cols-5">
        <KpiCard
          label="Readiness Score"
          value={`${dashboard?.interview_readiness_score ?? 0}/100`}
        />
        <KpiCard
          label="Avg Answer Score"
          value={`${dashboard?.average_answer_score ?? 0}%`}
        />
        <KpiCard
          label="Coding Accuracy"
          value={`${dashboard?.coding_accuracy ?? 0}%`}
        />
        <KpiCard
          label="Mock Interview"
          value={`${dashboard?.mock_interview_score ?? 0}/100`}
        />
        <KpiCard
          label="Learning Streak"
          value={`${dashboard?.learning_streak ?? 0} days`}
        />
      </div>

      {/* Weekly Performance Line Chart + Skill Bar Chart */}
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-5">
          <h2 className="text-sm font-semibold text-white">Weekly Performance Trend</h2>
          {trends.length === 0 ? (
            <p className="mt-4 text-xs text-slate-400">
              Complete answer evaluations to populate your performance line chart.
            </p>
          ) : (
            <svg viewBox="0 0 400 140" className="mt-4 h-36 w-full">
              <polyline
                fill="none"
                stroke="#6366f1"
                strokeWidth="3"
                points={trends
                  .map((pt, i) => {
                    const x = trends.length === 1 ? 200 : (i / (trends.length - 1)) * 380 + 10;
                    const y = 130 - (pt.average_score / 100) * 110;
                    return `${x},${y}`;
                  })
                  .join(" ")}
              />
            </svg>
          )}
        </div>

        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-5">
          <h2 className="text-sm font-semibold text-white">Skill-wise Proficiency</h2>
          {skills.length === 0 ? (
            <p className="mt-4 text-xs text-slate-400">
              No skill metrics recorded yet.
            </p>
          ) : (
            <div className="mt-4 space-y-3">
              {skills.map((s) => (
                <div key={s.skill} className="space-y-1 text-xs">
                  <div className="flex justify-between text-slate-300">
                    <span>{s.skill}</span>
                    <span>
                      {s.proficiency} ({s.average_score}%)
                    </span>
                  </div>
                  <div className="h-2 overflow-hidden rounded-full bg-slate-800">
                    <div
                      className="h-full rounded-full bg-indigo-500"
                      style={{ width: `${Math.min(100, Math.max(0, s.average_score))}%` }}
                    />
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Mock Interview History & AI Recommendations */}
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-5">
          <h2 className="text-sm font-semibold text-white">Mock Interview History</h2>
          {performance?.mock_interview_history.length ? (
            <ul className="mt-3 space-y-2 text-xs text-slate-300">
              {performance.mock_interview_history.map((h) => (
                <li
                  key={h.session_id}
                  className="flex items-center justify-between rounded bg-slate-950 p-2.5"
                >
                  <span>
                    {h.job_role} ({h.interview_type}) — {h.date}
                  </span>
                  <span className="font-semibold text-emerald-300">{h.final_score}/100</span>
                </li>
              ))}
            </ul>
          ) : (
            <p className="mt-3 text-xs text-slate-400">No completed mock interviews yet.</p>
          )}
        </div>

        <div className="rounded-xl border border-indigo-500/30 bg-indigo-950/20 p-5">
          <h2 className="text-sm font-semibold text-white">AI Recommendations</h2>
          <p className="mt-2 text-xs text-slate-300">
            {recommendations?.summary ??
              "Sign in and complete practice sessions for personalized recommendations."}
          </p>
          {recommendations?.recommended_activities && (
            <ul className="mt-3 list-disc space-y-1 pl-5 text-xs text-indigo-200">
              {recommendations.recommended_activities.map((act, idx) => (
                <li key={idx}>{act}</li>
              ))}
            </ul>
          )}
        </div>
      </div>
    </div>
  );
}

function KpiCard({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
      <div className="text-xs text-slate-400">{label}</div>
      <div className="mt-1 text-xl font-bold text-white">{value}</div>
    </div>
  );
}
