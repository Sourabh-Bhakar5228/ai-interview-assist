"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { AnimatedScoreRing } from "@/components/ui/AnimatedScoreRing";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { MotionCard } from "@/components/ui/MotionCard";
import { SkeletonCard } from "@/components/ui/SkeletonCard";
import { api } from "@/services/api";
import type {
  AtsReport,
  CandidateProfile,
  DashboardAnalytics,
  LearningProgressOverview,
} from "@/types";

export function DashboardOverviewCard() {
  const [analytics, setAnalytics] = useState<DashboardAnalytics | null>(null);
  const [learning, setLearning] = useState<LearningProgressOverview | null>(null);
  const [profile, setProfile] = useState<CandidateProfile | null>(null);
  const [atsReport, setAtsReport] = useState<AtsReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    Promise.all([
      api.getAnalyticsDashboard(),
      api.getLearningProgress(),
      api.getCandidateProfile(),
    ])
      .then(async ([dash, learn, prof]) => {
        setAnalytics(dash);
        setLearning(learn);
        setProfile(prof);
        if (prof.latest_ats_report_id) {
          try {
            const report = await api.getAtsReport(prof.latest_ats_report_id);
            setAtsReport(report);
          } catch {
            // Optional report
          }
        }
      })
      .catch((err) => {
        setError(err instanceof Error ? err.message : "Failed to load dashboard");
      })
      .finally(() => setLoading(false));
  }, []);

  if (loading) {
    return (
      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <SkeletonCard lines={3} />
        <SkeletonCard lines={3} />
      </div>
    );
  }
  if (error) return <ErrorAlert message={error} />;

  return (
    <div className="space-y-6">
      <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
        <MotionCard delay={0} className="flex items-center justify-between rounded-xl border border-slate-800 bg-slate-900/60 p-4">
          <div>
            <div className="text-xs text-slate-400">Readiness</div>
            <div className="mt-1 text-lg font-bold text-white">
              {analytics?.interview_readiness_score ?? 0}%
            </div>
          </div>
          <AnimatedScoreRing
            score={analytics?.interview_readiness_score ?? 0}
            label="Ready"
            size={64}
          />
        </MotionCard>

        <MotionCard delay={0.05} className="flex items-center justify-between rounded-xl border border-slate-800 bg-slate-900/60 p-4">
          <div>
            <div className="text-xs text-slate-400">Latest ATS</div>
            <div className="mt-1 text-lg font-bold text-white">
              {atsReport ? `${atsReport.overall_score}%` : "—"}
            </div>
          </div>
          <AnimatedScoreRing
            score={atsReport?.overall_score ?? 0}
            label="ATS"
            size={64}
          />
        </MotionCard>

        <MotionCard delay={0.1} className="rounded-xl border border-slate-800 bg-slate-900/60 p-5">
          <div className="text-xs text-slate-400">Coding Accuracy</div>
          <div className="mt-1 text-2xl font-bold text-white">
            {analytics?.coding_accuracy ?? 0}%
          </div>
        </MotionCard>

        <MotionCard delay={0.15} className="rounded-xl border border-slate-800 bg-slate-900/60 p-5">
          <div className="text-xs text-slate-400">Learning Streak</div>
          <div className="mt-1 text-2xl font-bold text-white">
            {learning?.current_streak_days ?? 0} days
          </div>
        </MotionCard>
      </div>

      {/* Candidate Resume & Skills Summary */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <MotionCard delay={0.15} className="space-y-3 rounded-xl border border-slate-800 bg-slate-900/60 p-5">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-semibold text-white">Resume & Skills Summary</h2>
            <Link href="/dashboard/resume" className="text-xs text-indigo-400 hover:underline">
              View Resume History
            </Link>
          </div>
          <p className="text-xs text-slate-400">
            {profile?.target_job_role
              ? `Target Role: ${profile.target_job_role}`
              : "Set your target job role in Profile & Settings."}
          </p>
          <div className="flex flex-wrap gap-1.5">
            {(profile?.technical_skills ?? []).slice(0, 10).map((skill) => (
              <span
                key={skill}
                className="rounded-full border border-slate-700 bg-slate-950 px-2.5 py-0.5 text-xs text-slate-200"
              >
                {skill}
              </span>
            ))}
          </div>
        </MotionCard>

        <MotionCard delay={0.2} className="space-y-3 rounded-xl border border-slate-800 bg-slate-900/60 p-5">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-semibold text-white">ATS Screening Summary</h2>
            <Link href="/dashboard/ats-report" className="text-xs text-indigo-400 hover:underline">
              Open Full Report
            </Link>
          </div>
          {atsReport ? (
            <p className="text-xs text-slate-300">
              Mode: <span className="uppercase">{atsReport.mode}</span> • Keyword Match:{" "}
              {atsReport.keyword_match_score}% • Skills Match: {atsReport.skills_match_score}%
            </p>
          ) : (
            <p className="text-xs text-slate-400">
              Upload your resume to generate an ATS compatibility report.
            </p>
          )}
          <div className="flex flex-wrap gap-3 pt-2">
            <Link
              href="/mock-interview"
              className="rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-indigo-500"
            >
              Start AI Interview
            </Link>
            <Link
              href="/resume/analysis"
              className="rounded-lg border border-slate-700 bg-slate-800 px-4 py-2 text-xs font-semibold text-slate-200 transition hover:bg-slate-700"
            >
              Company-Specific Preparation
            </Link>
          </div>
        </MotionCard>
      </div>
    </div>
  );
}
