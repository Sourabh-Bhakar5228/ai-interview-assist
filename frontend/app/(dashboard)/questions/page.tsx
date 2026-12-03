"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { EmptyState } from "@/components/ui/EmptyState";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { LoadingSpinner } from "@/components/ui/LoadingSpinner";
import { api } from "@/services/api";
import type { Difficulty, QuestionItem, TopicCategory } from "@/types";

export default function QuestionsPage() {
  const [categories, setCategories] = useState<TopicCategory[]>([]);
  const [questions, setQuestions] = useState<QuestionItem[]>([]);
  const [search, setSearch] = useState("");
  const [topic, setTopic] = useState("");
  const [difficulty, setDifficulty] = useState<"" | Difficulty>("");
  const [loading, setLoading] = useState(true);
  const [generating, setGenerating] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const fetchQuestions = async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await api.getQuestions({
        q: search.trim() || undefined,
        topic: topic || undefined,
        difficulty: difficulty || undefined,
        page: 1,
        limit: 20,
      });
      setQuestions(res.items);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load questions");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    api.getQuestionCategories().then(setCategories).catch(() => {});
    void fetchQuestions();
  }, []);

  const handleGenerate = async () => {
    const selectedTopic = topic || "JavaScript";
    const sub =
      categories.find((c) => c.topic === selectedTopic)?.subtopics[0] ?? "Fundamentals";
    setGenerating(true);
    setError(null);
    try {
      const created = await api.generateQuestion({
        topic: selectedTopic,
        subtopic: sub,
        difficulty: difficulty || "medium",
        save: true,
      });
      setQuestions((prev) => [created, ...prev]);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to generate question");
    } finally {
      setGenerating(false);
    }
  };

  const handleBookmark = async (id: string) => {
    try {
      const res = await api.toggleBookmark(id);
      setQuestions((prev) =>
        prev.map((q) => (q.id === id ? { ...q, is_bookmarked: res.is_bookmarked } : q))
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : "Bookmark failed");
    }
  };

  return (
    <section className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="text-2xl font-bold">Question Bank</h1>
        <button
          type="button"
          disabled={generating}
          onClick={() => void handleGenerate()}
          className="rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-500 disabled:opacity-50"
        >
          {generating ? "Generating..." : "Generate AI Question"}
        </button>
      </div>

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-4">
        <input
          type="text"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder="Search questions..."
          className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-white sm:col-span-2"
        />
        <select
          value={topic}
          onChange={(e) => setTopic(e.target.value)}
          className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-white"
        >
          <option value="">All Topics</option>
          {categories.map((c) => (
            <option key={c.topic} value={c.topic}>
              {c.topic}
            </option>
          ))}
        </select>
        <div className="flex gap-2">
          <select
            value={difficulty}
            onChange={(e) => setDifficulty(e.target.value as "" | Difficulty)}
            className="flex-1 rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-white"
          >
            <option value="">All Levels</option>
            <option value="easy">Easy</option>
            <option value="medium">Medium</option>
            <option value="hard">Hard</option>
          </select>
          <button
            type="button"
            onClick={() => void fetchQuestions()}
            className="rounded-lg border border-slate-700 bg-slate-800 px-3 py-2 text-xs text-white"
          >
            Filter
          </button>
        </div>
      </div>

      {error && <ErrorAlert message={error} />}
      {loading && <LoadingSpinner label="Loading questions..." />}

      {!loading && questions.length === 0 && (
        <EmptyState
          title="No questions found"
          description="Try adjusting your filters or click Generate AI Question."
        />
      )}

      <div className="space-y-3">
        {questions.map((q) => (
          <div
            key={q.id}
            className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-slate-800 bg-slate-900/60 p-4"
          >
            <div className="space-y-1">
              <Link
                href={`/questions/${q.id}`}
                className="text-sm font-semibold text-white hover:text-indigo-400"
              >
                {q.title}
              </Link>
              <div className="text-xs text-slate-400">
                {q.topic} • {q.subtopic} • <span className="uppercase">{q.difficulty}</span>
              </div>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => void handleBookmark(q.id)}
                className="rounded-lg border border-slate-700 px-3 py-1 text-xs text-slate-300 hover:bg-slate-800"
              >
                {q.is_bookmarked ? "Bookmarked" : "Bookmark"}
              </button>
              <Link
                href={`/questions/${q.id}`}
                className="rounded-lg bg-slate-800 px-3 py-1 text-xs text-white hover:bg-slate-700"
              >
                View
              </Link>
            </div>
          </div>
        ))}
      </div>
    </section>
  );
}
