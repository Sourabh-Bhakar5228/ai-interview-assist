"use client";

import { useEffect, useState } from "react";
import { EmptyState } from "@/components/ui/EmptyState";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { LoadingSpinner } from "@/components/ui/LoadingSpinner";
import { api } from "@/services/api";
import type { LearningPlan, LearningProgressOverview } from "@/types";

export default function LearningPage() {
  const [plan, setPlan] = useState<LearningPlan | null>(null);
  const [progress, setProgress] = useState<LearningProgressOverview | null>(null);
  const [level, setLevel] = useState("intermediate");
  const [loading, setLoading] = useState(true);
  const [generating, setGenerating] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadData = async () => {
    setLoading(true);
    setError(null);
    try {
      const [prog, daily] = await Promise.all([
        api.getLearningProgress(),
        api.generateLearningPlan({ level }),
      ]);
      setProgress(prog);
      setPlan(daily);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load learning roadmap");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadData();
  }, []);

  const handleGenerate = async (force = false) => {
    setGenerating(true);
    setError(null);
    try {
      const nextPlan = await api.generateLearningPlan({ level, force_regenerate: force });
      setPlan(nextPlan);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to generate plan");
    } finally {
      setGenerating(false);
    }
  };

  const handleCompleteTask = async (taskId: string) => {
    if (!plan) return;
    try {
      const updatedProg = await api.completeLearningTask({ plan_id: plan.id, task_id: taskId });
      setProgress(updatedProg);
      setPlan({
        ...plan,
        tasks: plan.tasks.map((t) => (t.task_id === taskId ? { ...t, completed: true } : t)),
      });
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to complete task");
    }
  };

  return (
    <section className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold">Personalized Learning Roadmap</h1>
          <p className="text-sm text-slate-400">
            Streak: {progress?.current_streak_days ?? 0} days | Completed:{" "}
            {progress?.today_tasks_completed ?? 0}/{progress?.today_tasks_total ?? 0} today
          </p>
        </div>
        <div className="flex items-center gap-2">
          <select
            value={level}
            onChange={(e) => setLevel(e.target.value)}
            className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-sm text-white"
          >
            <option value="beginner">Beginner</option>
            <option value="intermediate">Intermediate</option>
            <option value="advanced">Advanced</option>
          </select>
          <button
            type="button"
            disabled={generating}
            onClick={() => void handleGenerate(true)}
            className="rounded-lg bg-indigo-600 px-4 py-1.5 text-sm font-medium text-white hover:bg-indigo-500 disabled:opacity-50"
          >
            {generating ? "Generating..." : "Regenerate Plan"}
          </button>
        </div>
      </div>

      {error && <ErrorAlert message={error} />}
      {loading && <LoadingSpinner label="Loading your daily study plan..." />}

      {!loading && !plan && (
        <EmptyState
          title="No study plan yet"
          description="Click Regenerate Plan to create your personalized daily study roadmap."
        />
      )}

      {plan && (
        <div className="space-y-4">
          {plan.tasks.map((task) => (
            <div
              key={task.task_id}
              className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-slate-800 bg-slate-900/60 p-4"
            >
              <div className="space-y-1">
                <div className="flex items-center gap-2">
                  <span className="rounded bg-indigo-950 px-2 py-0.5 text-xs text-indigo-300">
                    {task.task_type}
                  </span>
                  <h3 className="text-sm font-semibold text-white">{task.title}</h3>
                </div>
                <p className="text-xs text-slate-400">
                  {task.topic} / {task.subtopic} • ~{task.estimated_minutes} min
                </p>
                <p className="text-xs text-slate-300">{task.description}</p>
              </div>
              <button
                type="button"
                disabled={task.completed}
                onClick={() => void handleCompleteTask(task.task_id)}
                className={`rounded-lg px-3.5 py-1.5 text-xs font-medium ${
                  task.completed
                    ? "bg-emerald-950 text-emerald-300"
                    : "bg-indigo-600 text-white hover:bg-indigo-500"
                }`}
              >
                {task.completed ? "Completed" : "Mark Complete"}
              </button>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
