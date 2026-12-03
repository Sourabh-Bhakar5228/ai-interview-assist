"use client";

import Link from "next/link";
import { useParams } from "next/navigation";
import { useEffect, useState } from "react";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { LoadingSpinner } from "@/components/ui/LoadingSpinner";
import { api } from "@/services/api";
import type { QuestionItem } from "@/types";

export default function QuestionDetailPage() {
  const params = useParams<{ id: string }>();
  const [question, setQuestion] = useState<QuestionItem | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!params?.id) return;
    api
      .getQuestionById(params.id)
      .then(setQuestion)
      .catch((err) => setError(err instanceof Error ? err.message : "Failed to load question"))
      .finally(() => setLoading(false));
  }, [params?.id]);

  if (loading) return <LoadingSpinner label="Loading question..." />;
  if (error) return <ErrorAlert message={error} />;
  if (!question) return null;

  return (
    <section className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-white">{question.title}</h1>
          <p className="text-xs text-slate-400">
            {question.topic} / {question.subtopic} • {question.difficulty.toUpperCase()}
          </p>
        </div>
        <Link
          href={`/evaluator?questionId=${question.id}`}
          className="rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-500"
        >
          Practice & Evaluate Answer
        </Link>
      </div>

      <div className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/60 p-6 text-sm text-slate-200">
        <div>
          <h2 className="text-xs font-semibold uppercase text-slate-400">Question</h2>
          <p className="mt-1">{question.question}</p>
        </div>
        <div>
          <h2 className="text-xs font-semibold uppercase text-slate-400">Simple Explanation</h2>
          <p className="mt-1 text-slate-300">{question.simple_explanation}</p>
        </div>
        <div>
          <h2 className="text-xs font-semibold uppercase text-slate-400">
            Interview-Ready Answer
          </h2>
          <p className="mt-1 text-slate-300">{question.interview_ready_answer}</p>
        </div>
        <div>
          <h2 className="text-xs font-semibold uppercase text-slate-400">Real-World Example</h2>
          <p className="mt-1 text-slate-300">{question.real_world_example}</p>
        </div>
        {question.code_example && (
          <div>
            <h2 className="text-xs font-semibold uppercase text-slate-400">Code Example</h2>
            <pre className="mt-1 overflow-x-auto rounded-lg bg-slate-950 p-3 font-mono text-xs text-emerald-300">
              {question.code_example}
            </pre>
          </div>
        )}
      </div>
    </section>
  );
}
