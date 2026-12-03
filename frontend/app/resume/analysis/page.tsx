"use client";

import { motion } from "framer-motion";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { AnimatedScoreRing } from "@/components/ui/AnimatedScoreRing";
import { EmptyState } from "@/components/ui/EmptyState";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { SkeletonCard } from "@/components/ui/SkeletonCard";
import { api } from "@/services/api";
import { useAtsStore } from "@/stores/useAtsStore";
import { useAuthStore } from "@/stores/useAuthStore";

export default function ResumeAnalysisPage() {
  const router = useRouter();
  const { uploadedResume, sessionToken, atsReport, hydrateTemp, setAtsReport } = useAtsStore();
  const { user, hydrate } = useAuthStore();

  const [mode, setMode] = useState<"general" | "job_specific">("general");
  const [jdTitle, setJdTitle] = useState("");
  const [jdCompany, setJdCompany] = useState("");
  const [jdText, setJdText] = useState("");
  const [analyzing, setAnalyzing] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    hydrateTemp();
    void hydrate();
  }, [hydrateTemp, hydrate]);

  const runAnalysis = async () => {
    if (!uploadedResume) return;
    setAnalyzing(true);
    setError(null);
    try {
      const report =
        mode === "general"
          ? await api.analyzeGeneralAts(uploadedResume.resume_id, sessionToken)
          : await api.analyzeJobSpecificAts(
              {
                resume_id: uploadedResume.resume_id,
                title: jdTitle.trim() || undefined,
                company: jdCompany.trim() || undefined,
                job_description: jdText.trim(),
              },
              sessionToken
            );
      setAtsReport(report);
    } catch (err) {
      setError(err instanceof Error ? err.message : "ATS analysis failed");
    } finally {
      setAnalyzing(false);
    }
  };

  const downloadReport = () => {
    if (!atsReport) return;
    const blob = new Blob([JSON.stringify(atsReport, null, 2)], {
      type: "application/json",
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `interviewiq-ats-report-${atsReport.id}.json`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleContinueToPrep = async () => {
    if (user && sessionToken) {
      try {
        await api.claimTemporaryResume(sessionToken);
      } catch {
        // Proceed to dashboard
      }
      router.push("/dashboard");
    } else if (user) {
      router.push("/dashboard");
    } else {
      router.push("/auth/register?claim=1");
    }
  };

  if (!uploadedResume) {
    return (
      <main className="min-h-screen bg-slate-950 px-6 py-14 text-slate-100">
        <div className="mx-auto max-w-3xl space-y-6">
          <EmptyState
            title="No resume uploaded yet"
            description="Upload your PDF or DOCX resume to run General or Job-Specific ATS analysis."
          />
          <div className="text-center">
            <Link
              href="/resume/upload"
              className="rounded-lg bg-indigo-600 px-5 py-2.5 text-sm font-semibold text-white"
            >
              Upload Your Resume
            </Link>
          </div>
        </div>
      </main>
    );
  }

  return (
    <main className="min-h-screen bg-slate-950 px-6 py-10 text-slate-100">
      <div className="mx-auto max-w-5xl space-y-8">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="text-2xl font-bold text-white">ATS Resume Analysis</h1>
            <p className="text-xs text-slate-400">
              File: {uploadedResume.original_filename} •{" "}
              {uploadedResume.candidate_name ?? "Candidate"} (
              {uploadedResume.candidate_email ?? "email not detected"})
            </p>
          </div>
          <Link
            href="/resume/upload"
            className="rounded-lg border border-slate-700 px-3.5 py-1.5 text-xs text-slate-300"
          >
            Upload Different Resume
          </Link>
        </div>

        {/* Parsed Resume Summary */}
        <div className="grid grid-cols-1 gap-4 rounded-xl border border-slate-800 bg-slate-900/60 p-5 md:grid-cols-3 text-xs">
          <div>
            <h2 className="font-semibold text-slate-400 uppercase">Skills</h2>
            <p className="mt-1 text-slate-200">
              {uploadedResume.skills.join(", ") || "None detected"}
            </p>
          </div>
          <div>
            <h2 className="font-semibold text-slate-400 uppercase">Experience</h2>
            <ul className="mt-1 list-disc pl-4 text-slate-200">
              {uploadedResume.experience.slice(0, 3).map((e, i) => (
                <li key={i}>{e}</li>
              ))}
            </ul>
          </div>
          <div>
            <h2 className="font-semibold text-slate-400 uppercase">Education</h2>
            <ul className="mt-1 list-disc pl-4 text-slate-200">
              {uploadedResume.education.slice(0, 3).map((ed, i) => (
                <li key={i}>{ed}</li>
              ))}
            </ul>
          </div>
        </div>

        {/* Mode Selector */}
        <div className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/60 p-6">
          <div className="flex gap-2">
            <button
              type="button"
              onClick={() => setMode("general")}
              className={`rounded-lg px-4 py-2 text-xs font-semibold ${
                mode === "general"
                  ? "bg-indigo-600 text-white"
                  : "border border-slate-700 text-slate-300"
              }`}
            >
              A. General ATS Analysis
            </button>
            <button
              type="button"
              onClick={() => setMode("job_specific")}
              className={`rounded-lg px-4 py-2 text-xs font-semibold ${
                mode === "job_specific"
                  ? "bg-indigo-600 text-white"
                  : "border border-slate-700 text-slate-300"
              }`}
            >
              B. Job-Specific ATS Analysis
            </button>
          </div>

          {mode === "job_specific" && (
            <div className="space-y-3">
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <input
                  type="text"
                  value={jdTitle}
                  onChange={(e) => setJdTitle(e.target.value)}
                  placeholder="Job Title (optional)"
                  className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
                />
                <input
                  type="text"
                  value={jdCompany}
                  onChange={(e) => setJdCompany(e.target.value)}
                  placeholder="Company (optional)"
                  className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
                />
              </div>
              <textarea
                rows={5}
                value={jdText}
                onChange={(e) => setJdText(e.target.value)}
                placeholder="Paste the Job Description here (min 20 characters)..."
                className="w-full rounded-lg border border-slate-700 bg-slate-950 p-3 text-sm text-white"
              />
            </div>
          )}

          {error && <ErrorAlert message={error} />}
          {analyzing && <SkeletonCard lines={4} />}

          <button
            type="button"
            disabled={analyzing || (mode === "job_specific" && jdText.trim().length < 20)}
            onClick={runAnalysis}
            className="rounded-lg bg-indigo-600 px-5 py-2.5 text-sm font-semibold text-white transition hover:bg-indigo-500 disabled:opacity-50"
          >
            {analyzing ? "Analyzing..." : "Run ATS Analysis"}
          </button>
        </div>

        {/* ATS Report */}
        {atsReport && (
          <motion.div
            initial={{ opacity: 0, y: 14 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.4 }}
            className="space-y-6 rounded-2xl border border-indigo-500/30 bg-slate-900 p-6"
          >
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div>
                <h2 className="text-xl font-bold text-white">ATS Compatibility Report</h2>
                <p className="text-xs text-slate-400">{atsReport.disclaimer}</p>
              </div>
              <AnimatedScoreRing score={atsReport.overall_score} label="ATS Score" />
            </div>

            <div className="grid grid-cols-2 gap-3 sm:grid-cols-4 text-xs">
              <ScoreBox label="Keyword Match" value={atsReport.keyword_match_score} />
              <ScoreBox label="Skills Match" value={atsReport.skills_match_score} />
              <ScoreBox label="Experience" value={atsReport.experience_relevance_score} />
              <ScoreBox label="Formatting" value={atsReport.formatting_score} />
            </div>

            <div className="grid grid-cols-1 gap-4 md:grid-cols-2 text-xs">
              <ListCard title="Matched Keywords" items={atsReport.matched_keywords} tone="emerald" />
              <ListCard title="Missing Keywords" items={atsReport.missing_keywords} tone="amber" />
              <ListCard title="Resume Strengths" items={atsReport.strengths} tone="emerald" />
              <ListCard title="Resume Weaknesses" items={atsReport.weaknesses} tone="rose" />
            </div>

            <ListCard
              title="AI Recommendations"
              items={atsReport.recommendations}
              tone="indigo"
            />

            <div className="flex flex-wrap gap-3 border-t border-slate-800 pt-4">
              <Link
                href="/resume/upload"
                className="rounded-lg border border-slate-700 px-4 py-2 text-xs font-semibold text-white hover:bg-slate-800"
              >
                Improve My Resume
              </Link>
              <button
                type="button"
                onClick={downloadReport}
                className="rounded-lg border border-slate-700 px-4 py-2 text-xs font-semibold text-white hover:bg-slate-800"
              >
                Download ATS Report
              </button>
              <button
                type="button"
                onClick={handleContinueToPrep}
                className="rounded-lg bg-emerald-600 px-5 py-2 text-xs font-semibold text-white hover:bg-emerald-500"
              >
                Continue to Interview Preparation
              </button>
            </div>
          </motion.div>
        )}
      </div>
    </main>
  );
}

function ScoreBox({ label, value }: { label: string; value: number }) {
  return (
    <div className="rounded-lg border border-slate-800 bg-slate-950 p-3">
      <div className="text-slate-400">{label}</div>
      <div className="mt-1 text-lg font-bold text-white">{value}%</div>
    </div>
  );
}

function ListCard({
  title,
  items,
  tone,
}: {
  title: string;
  items: string[];
  tone: "emerald" | "amber" | "rose" | "indigo";
}) {
  const colorMap = {
    emerald: "text-emerald-300",
    amber: "text-amber-300",
    rose: "text-rose-300",
    indigo: "text-indigo-300",
  };
  return (
    <div className="rounded-lg border border-slate-800 bg-slate-950 p-4 text-xs">
      <h3 className={`font-semibold ${colorMap[tone]}`}>{title}</h3>
      {items.length === 0 ? (
        <p className="mt-1 text-slate-500">None reported</p>
      ) : (
        <ul className="mt-1.5 list-disc space-y-1 pl-4 text-slate-300">
          {items.map((item, idx) => (
            <li key={idx}>{item}</li>
          ))}
        </ul>
      )}
    </div>
  );
}
