"use client";

import { useEffect, useState, type FormEvent } from "react";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { api } from "@/services/api";
import type { ResumeReport, ResumeUploadResult } from "@/types";

export default function ResumePage() {
  const [file, setFile] = useState<File | null>(null);
  const [uploaded, setUploaded] = useState<ResumeUploadResult | null>(null);
  const [jdTitle, setJdTitle] = useState("");
  const [jdText, setJdText] = useState("");
  const [report, setReport] = useState<ResumeReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.getResumeReport().then(setReport).catch(() => {});
  }, []);

  const handleUpload = async (e: FormEvent) => {
    e.preventDefault();
    if (!file) {
      setError("Select a PDF or DOCX resume file.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const res = await api.uploadResume(file);
      setUploaded(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Upload failed");
    } finally {
      setBusy(false);
    }
  };

  const handleAnalyze = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      let jdId: string | undefined;
      if (jdTitle.trim() && jdText.trim().length >= 20) {
        const jdRes = await api.analyzeJd({
          title: jdTitle.trim(),
          job_description: jdText.trim(),
        });
        jdId = jdRes.id;
      }
      const nextReport = await api.analyzeResume({
        resume_id: uploaded?.id,
        jd_id: jdId,
      });
      setReport(nextReport);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Analysis failed");
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="space-y-6">
      <h1 className="text-2xl font-bold">AI Resume & JD Analyzer</h1>
      {error && <ErrorAlert message={error} />}

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
        <form
          onSubmit={handleUpload}
          className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/60 p-6"
        >
          <h2 className="text-sm font-semibold text-white">1. Upload Resume (PDF / DOCX)</h2>
          <input
            type="file"
            accept=".pdf,.docx"
            onChange={(e) => setFile(e.target.files?.[0] ?? null)}
            className="block w-full text-xs text-slate-300"
          />
          <button
            type="submit"
            disabled={busy}
            className="rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-500 disabled:opacity-50"
          >
            {busy ? "Uploading..." : "Upload & Parse Resume"}
          </button>
          {uploaded && (
            <div className="text-xs text-emerald-300">
              Parsed {uploaded.original_filename}: {uploaded.parsed_skills.join(", ")}
            </div>
          )}
        </form>

        <form
          onSubmit={handleAnalyze}
          className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/60 p-6"
        >
          <h2 className="text-sm font-semibold text-white">2. Compare with Job Description</h2>
          <input
            type="text"
            value={jdTitle}
            onChange={(e) => setJdTitle(e.target.value)}
            placeholder="Target Role Title (optional)"
            className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
          />
          <textarea
            rows={4}
            value={jdText}
            onChange={(e) => setJdText(e.target.value)}
            placeholder="Paste job description..."
            className="w-full rounded-lg border border-slate-700 bg-slate-950 p-3 text-sm text-white"
          />
          <button
            type="submit"
            disabled={busy}
            className="rounded-lg bg-emerald-600 px-4 py-2 text-xs font-semibold text-white hover:bg-emerald-500 disabled:opacity-50"
          >
            {busy ? "Analyzing..." : "Generate Match & Questions"}
          </button>
        </form>
      </div>

      {report && (
        <div className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/60 p-6 text-sm">
          <div className="flex items-center justify-between">
            <h2 className="font-semibold text-white">Resume Analysis Report</h2>
            <span className="rounded bg-indigo-600 px-2.5 py-0.5 text-xs font-bold text-white">
              Match: {report.match_score}/100
            </span>
          </div>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 text-xs">
            <div>
              <h3 className="font-semibold text-emerald-300">Strengths</h3>
              <ul className="mt-1 list-disc pl-4 text-slate-300">
                {report.resume_strengths.map((s, i) => (
                  <li key={i}>{s}</li>
                ))}
              </ul>
            </div>
            <div>
              <h3 className="font-semibold text-amber-300">Missing Skills</h3>
              <ul className="mt-1 list-disc pl-4 text-slate-300">
                {report.missing_skills.map((s, i) => (
                  <li key={i}>{s}</li>
                ))}
              </ul>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
