"use client";

import Link from "next/link";
import { useEffect, useState, type FormEvent } from "react";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { api } from "@/services/api";
import type { Difficulty, MockInterviewSession } from "@/types";

export default function MockInterviewPage() {
  const [interviewType, setInterviewType] = useState("technical");
  const [jobRole, setJobRole] = useState("Full-Stack Engineer");
  const [experienceLevel, setExperienceLevel] = useState("intermediate");
  const [difficulty, setDifficulty] = useState<Difficulty>("medium");
  const [session, setSession] = useState<MockInterviewSession | null>(null);
  const [history, setHistory] = useState<MockInterviewSession[]>([]);
  const [answer, setAnswer] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getMockHistory(1, 5)
      .then((res) => setHistory(res.items))
      .catch(() => {});
  }, []);

  const handleStart = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const started = await api.startMockInterview({
        interview_type: interviewType,
        job_role: jobRole.trim(),
        experience_level: experienceLevel,
        difficulty,
        mode: "text",
      });
      setSession(started);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to start interview");
    } finally {
      setBusy(false);
    }
  };

  const handleAnswer = async () => {
    if (!session || !answer.trim()) return;
    setBusy(true);
    setError(null);
    try {
      const updated = await api.submitMockAnswer({
        session_id: session.id,
        answer: answer.trim(),
      });
      setSession(updated);
      setAnswer("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to submit answer");
    } finally {
      setBusy(false);
    }
  };

  const handleEnd = async () => {
    if (!session) return;
    setBusy(true);
    try {
      const ended = await api.endMockInterview(session.id);
      setSession(ended);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to end interview");
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="text-2xl font-bold">Mock Interview</h1>
        <Link
          href="/interview"
          className="rounded-lg border border-indigo-500/40 bg-indigo-950/40 px-4 py-1.5 text-xs font-medium text-indigo-200 hover:bg-indigo-950"
        >
          Open Voice / Video Room
        </Link>
      </div>

      {error && <ErrorAlert message={error} />}

      {!session && (
        <form
          onSubmit={handleStart}
          className="grid grid-cols-1 gap-4 rounded-xl border border-slate-800 bg-slate-900/60 p-6 sm:grid-cols-2"
        >
          <select
            value={interviewType}
            onChange={(e) => setInterviewType(e.target.value)}
            className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
          >
            <option value="technical">Technical</option>
            <option value="hr">HR</option>
            <option value="javascript">JavaScript</option>
            <option value="react">React</option>
            <option value="nodejs">Node.js</option>
            <option value="mern_full_stack">MERN Full-Stack</option>
            <option value="system_design">System Design</option>
          </select>
          <input
            type="text"
            required
            value={jobRole}
            onChange={(e) => setJobRole(e.target.value)}
            placeholder="Target Job Role"
            className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
          />
          <select
            value={experienceLevel}
            onChange={(e) => setExperienceLevel(e.target.value)}
            className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
          >
            <option value="beginner">Beginner</option>
            <option value="intermediate">Intermediate</option>
            <option value="advanced">Advanced</option>
          </select>
          <select
            value={difficulty}
            onChange={(e) => setDifficulty(e.target.value as Difficulty)}
            className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
          >
            <option value="easy">Easy</option>
            <option value="medium">Medium</option>
            <option value="hard">Hard</option>
          </select>
          <button
            type="submit"
            disabled={busy}
            className="rounded-lg bg-indigo-600 py-2.5 text-sm font-semibold text-white hover:bg-indigo-500 sm:col-span-2"
          >
            {busy ? "Starting..." : "Start Mock Interview"}
          </button>
        </form>
      )}

      {session && (
        <div className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/60 p-6">
          <div className="flex items-center justify-between text-xs text-slate-400">
            <span>
              Session: <code>{session.id}</code> • Status: {session.status}
            </span>
            {session.status === "in_progress" && (
              <button
                type="button"
                onClick={() => void handleEnd()}
                className="rounded border border-rose-500/40 px-3 py-1 text-rose-300"
              >
                End Early
              </button>
            )}
          </div>

          {session.current_question && (
            <div className="rounded-lg border border-indigo-500/30 bg-indigo-950/20 p-4 text-sm text-white">
              {session.current_question}
            </div>
          )}

          {session.status === "in_progress" && (
            <div className="space-y-2">
              <textarea
                rows={4}
                value={answer}
                onChange={(e) => setAnswer(e.target.value)}
                placeholder="Type your response..."
                className="w-full rounded-lg border border-slate-700 bg-slate-950 p-3 text-sm text-white"
              />
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleAnswer()}
                className="rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-500"
              >
                {busy ? "Submitting..." : "Submit Answer"}
              </button>
            </div>
          )}

          {session.report && (
            <div className="rounded-lg border border-emerald-500/30 bg-emerald-950/20 p-4 text-sm">
              <div className="font-bold text-emerald-300">
                Final Score: {session.report.final_score}/100
              </div>
              <p className="mt-1 text-slate-300">{session.report.summary}</p>
            </div>
          )}
        </div>
      )}

      {history.length > 0 && (
        <div className="space-y-2">
          <h2 className="text-sm font-semibold text-white">Past Sessions</h2>
          {history.map((h) => (
            <div
              key={h.id}
              className="flex items-center justify-between rounded-xl border border-slate-800 bg-slate-900/60 p-3 text-xs text-slate-300"
            >
              <span>
                {h.job_role} ({h.interview_type}) — {h.status}
              </span>
              <span>{h.report ? `${h.report.final_score}/100` : "—"}</span>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
