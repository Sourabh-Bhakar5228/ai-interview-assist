"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { EmptyState } from "@/components/ui/EmptyState";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { LoadingSpinner } from "@/components/ui/LoadingSpinner";
import { api } from "@/services/api";
import type { AtsReport } from "@/types";

export default function DashboardAtsReportPage() {
  const [report, setReport] = useState<AtsReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getCandidateProfile()
      .then(async (prof) => {
        if (prof.latest_ats_report_id) {
          const rep = await api.getAtsReport(prof.latest_ats_report_id);
          setReport(rep);
        }
      })
      .catch((err) => setError(err instanceof Error ? err.message : "Failed to load ATS report"))
      .finally(() => setLoading(false));
  }, []);

  if (loading) return <LoadingSpinner label="Loading ATS report..." />;
  if (error) return <ErrorAlert message={error} />;

  if (!report) {
    return (
      <section className="space-y-4">
        <h1 className="text-2xl font-bold">ATS Report</h1>
        <EmptyState
          title="No ATS report available"
          description="Upload your resume and run General or Job-Specific ATS analysis."
        />
        <Link
          href="/resume/upload"
          className="inline-block rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white"
        >
          Upload Resume
        </Link>
      </section>
    );
  }

  return (
    <section className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold">ATS Compatibility Report</h1>
          <p className="text-xs text-slate-400">{report.disclaimer}</p>
        </div>
        <div className="rounded-xl bg-indigo-600 px-4 py-2 text-center">
          <div className="text-xs text-indigo-100">Overall Score</div>
          <div className="text-2xl font-bold text-white">{report.overall_score}/100</div>
        </div>
      </div>

      <div className="grid grid-cols-2 gap-4 sm:grid-cols-4 text-xs">
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
          <div className="text-slate-400">Keyword Match</div>
          <div className="mt-1 text-lg font-bold text-white">{report.keyword_match_score}%</div>
        </div>
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
          <div className="text-slate-400">Skills Match</div>
          <div className="mt-1 text-lg font-bold text-white">{report.skills_match_score}%</div>
        </div>
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
          <div className="text-slate-400">Experience</div>
          <div className="mt-1 text-lg font-bold text-white">
            {report.experience_relevance_score}%
          </div>
        </div>
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
          <div className="text-slate-400">Formatting</div>
          <div className="mt-1 text-lg font-bold text-white">{report.formatting_score}%</div>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2 text-xs">
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
          <h2 className="font-semibold text-emerald-300">Strengths</h2>
          <ul className="mt-2 list-disc space-y-1 pl-4 text-slate-300">
            {report.strengths.map((s, i) => (
              <li key={i}>{s}</li>
            ))}
          </ul>
        </div>
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
          <h2 className="font-semibold text-amber-300">Missing Keywords</h2>
          <ul className="mt-2 list-disc space-y-1 pl-4 text-slate-300">
            {report.missing_keywords.map((k, i) => (
              <li key={i}>{k}</li>
            ))}
          </ul>
        </div>
      </div>
    </section>
  );
}
