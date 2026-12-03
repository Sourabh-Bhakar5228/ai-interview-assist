"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { EmptyState } from "@/components/ui/EmptyState";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { LoadingSpinner } from "@/components/ui/LoadingSpinner";
import { api } from "@/services/api";
import type { CandidateProfile, ResumeHistoryItem } from "@/types";

export default function DashboardResumePage() {
  const [profile, setProfile] = useState<CandidateProfile | null>(null);
  const [history, setHistory] = useState<ResumeHistoryItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    Promise.all([api.getCandidateProfile(), api.getResumeHistory()])
      .then(([prof, hist]) => {
        setProfile(prof);
        setHistory(hist);
      })
      .catch((err) => setError(err instanceof Error ? err.message : "Failed to load resumes"))
      .finally(() => setLoading(false));
  }, []);

  if (loading) return <LoadingSpinner label="Loading candidate profile & resumes..." />;
  if (error) return <ErrorAlert message={error} />;

  return (
    <section className="space-y-6">
      <div className="flex items-center justify-between">
        <h1 className="text-2xl font-bold">Candidate Resume & Profile</h1>
        <Link
          href="/resume/upload"
          className="rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white"
        >
          Upload New Resume
        </Link>
      </div>

      {profile && (
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-6 space-y-3 text-xs">
          <div className="text-base font-semibold text-white">{profile.name}</div>
          <div className="text-slate-400">
            {profile.email} {profile.phone ? `• ${profile.phone}` : ""}
          </div>
          <div>
            <span className="font-semibold text-slate-300">Technical Skills:</span>{" "}
            {profile.technical_skills.join(", ") || "—"}
          </div>
          <div>
            <span className="font-semibold text-slate-300">Education:</span>{" "}
            {profile.education.join(" | ") || "—"}
          </div>
        </div>
      )}

      <div className="space-y-3">
        <h2 className="text-sm font-semibold text-white">Resume Upload History</h2>
        {history.length === 0 ? (
          <EmptyState
            title="No resumes uploaded yet"
            description="Upload a PDF or DOCX resume to track ATS scores over time."
          />
        ) : (
          history.map((item) => (
            <div
              key={item.resume.resume_id}
              className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-slate-800 bg-slate-900/60 p-4 text-xs"
            >
              <div>
                <div className="font-semibold text-white">{item.resume.original_filename}</div>
                <div className="text-slate-400">
                  {(item.resume.file_size_bytes / 1024).toFixed(1)} KB •{" "}
                  {item.resume.file_type.toUpperCase()}
                </div>
              </div>
              {item.latest_report ? (
                <span className="rounded bg-indigo-600 px-2.5 py-1 font-semibold text-white">
                  ATS: {item.latest_report.overall_score}/100
                </span>
              ) : (
                <span className="text-slate-500">Not analyzed</span>
              )}
            </div>
          ))
        )}
      </div>
    </section>
  );
}
