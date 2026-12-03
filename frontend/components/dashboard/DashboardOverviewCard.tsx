"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { LoadingSpinner } from "@/components/ui/LoadingSpinner";
import { api } from "@/services/api";
import type { DashboardAnalytics, LearningProgressOverview } from "@/types";

export function DashboardOverviewCard() {
  const [analytics, setAnalytics] = useState<DashboardAnalytics | null>(null);
  const [learning, setLearning] = useState<LearningProgressOverview | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    Promise.all([api.getAnalyticsDashboard(), api.getLearningProgress()])
      .then(([dash, learn]) => {
        setAnalytics(dash);
        setLearning(learn);
      })
      .catch((err) => {
        setError(err instanceof Error ? err.message : "Failed to load dashboard");
      })
      .finally(() => setLoading(false));
  }, []);

  if (loading) return <LoadingSpinner label="Loading dashboard metrics..." />;
  if (error) return <ErrorAlert message={error} />;

  return (
    <div className="space-y-6">
      <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
        <StatCard
          label="Readiness Score"
          value={`${analytics?.interview_readiness_score ?? 0}/100`}
        />
        <StatCard
          label="Avg Answer Score"
          value={`${analytics?.average_answer_score ?? 0}%`}
        />
        <StatCard
          label="Coding Accuracy"
          value={`${analytics?.coding_accuracy ?? 0}%`}
        />
        <StatCard
          label="Learning Streak"
          value={`${learning?.current_streak_days ?? 0} days`}
        />
      </div>

      <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
        <QuickLink
          href="/questions"
          title="Practice Questions"
          desc="Browse topics, bookmark questions, or generate AI questions."
        />
        <QuickLink
          href="/evaluator"
          title="AI Answer Evaluator"
          desc="Submit written answers for 6-criterion Gemini scoring."
        />
        <QuickLink
          href="/mock-interview"
          title="Start Mock Interview"
          desc="Run a timed AI interview in text, voice, or video mode."
        />
      </div>
    </div>
  );
}

function StatCard({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-5">
      <div className="text-xs text-slate-400">{label}</div>
      <div className="mt-1 text-2xl font-bold text-white">{value}</div>
    </div>
  );
}

function QuickLink({ href, title, desc }: { href: string; title: string; desc: string }) {
  return (
    <Link
      href={href}
      className="rounded-xl border border-slate-800 bg-slate-900/60 p-5 transition hover:border-indigo-500/60"
    >
      <h3 className="text-sm font-semibold text-white">{title}</h3>
      <p className="mt-1 text-xs text-slate-400">{desc}</p>
    </Link>
  );
}
