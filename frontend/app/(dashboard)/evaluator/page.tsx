"use client";

import { useEffect, useState, type FormEvent } from "react";
import { EmptyState } from "@/components/ui/EmptyState";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { api } from "@/services/api";
import type { AnswerEvaluation } from "@/types";

export default function EvaluatorPage() {
  const [topic, setTopic] = useState("JavaScript");
  const [questionText, setQuestionText] = useState("");
  const [userAnswer, setUserAnswer] = useState("");
  const [result, setResult] = useState<AnswerEvaluation | null>(null);
  const [history, setHistory] = useState<AnswerEvaluation[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getAnswerHistory(1, 5)
      .then((res) => setHistory(res.items))
      .catch(() => {});
  }, []);

  const handleEvaluate = async (e: FormEvent) => {
    e.preventDefault();
    if (questionText.trim().length < 10 || userAnswer.trim().length < 10) {
      setError("Question and answer must each be at least 10 characters.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const evaluated = await api.evaluateAnswer({
        topic: topic.trim(),
        question_text: questionText.trim(),
        user_answer: userAnswer.trim(),
      });
      setResult(evaluated);
      setHistory((prev) => [evaluated, ...prev]);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Evaluation failed");
    } finally {
      setLoading(false);
    }
  };

  return (
    <section className="space-y-6">
      <h1 className="text-2xl font-bold">AI Answer Evaluator</h1>
      {error && <ErrorAlert message={error} />}

      <form
        onSubmit={handleEvaluate}
        className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/60 p-6"
      >
        <input
          type="text"
          value={topic}
          onChange={(e) => setTopic(e.target.value)}
          placeholder="Topic (e.g. JavaScript, Rust, System Design)"
          className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
        />
        <textarea
          rows={2}
          value={questionText}
          onChange={(e) => setQuestionText(e.target.value)}
          placeholder="Interview question..."
          className="w-full rounded-lg border border-slate-700 bg-slate-950 p-3 text-sm text-white"
        />
        <textarea
          rows={5}
          value={userAnswer}
          onChange={(e) => setUserAnswer(e.target.value)}
          placeholder="Write your interview answer here..."
          className="w-full rounded-lg border border-slate-700 bg-slate-950 p-3 text-sm text-white"
        />
        <button
          type="submit"
          disabled={loading}
          className="rounded-lg bg-indigo-600 px-5 py-2 text-sm font-semibold text-white hover:bg-indigo-500 disabled:opacity-50"
        >
          {loading ? "Evaluating..." : "Evaluate Answer"}
        </button>
      </form>

      {result && (
        <div className="space-y-3 rounded-xl border border-indigo-500/30 bg-indigo-950/20 p-6 text-sm">
          <div className="flex items-center justify-between">
            <h2 className="font-semibold text-white">Evaluation Result</h2>
            <span className="rounded bg-indigo-600 px-2.5 py-0.5 text-xs font-bold text-white">
              Score: {result.overall_score}/100
            </span>
          </div>
          <p className="text-slate-300">{result.correctness_analysis}</p>
          <div>
            <h3 className="text-xs font-semibold uppercase text-slate-400">
              Improved Interview-Ready Answer
            </h3>
            <p className="mt-1 text-slate-200">{result.improved_interview_ready_answer}</p>
          </div>
        </div>
      )}

      <div className="space-y-3">
        <h2 className="text-sm font-semibold text-white">Recent Evaluations</h2>
        {history.length === 0 ? (
          <EmptyState
            title="No evaluations yet"
            description="Submit an answer above to receive AI scoring and feedback."
          />
        ) : (
          history.map((h) => (
            <div
              key={h.id}
              className="flex items-center justify-between rounded-xl border border-slate-800 bg-slate-900/60 p-4 text-xs"
            >
              <span className="text-slate-200">
                {h.topic}: {h.question_text.slice(0, 80)}
              </span>
              <span className="font-semibold text-emerald-300">{h.overall_score}/100</span>
            </div>
          ))
        )}
      </div>
    </section>
  );
}
