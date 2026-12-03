"use client";

import { useHealthCheck } from "@/hooks/useHealthCheck";

export function HealthBadge() {
  const { backendHealth, loading, error } = useHealthCheck();

  if (loading) {
    return (
      <span className="inline-flex items-center gap-2 rounded-full border border-slate-700 bg-slate-900 px-3 py-1 text-xs text-slate-300">
        <span className="h-2 w-2 animate-pulse rounded-full bg-amber-400" />
        Checking backend...
      </span>
    );
  }

  if (error || !backendHealth) {
    return (
      <span className="inline-flex items-center gap-2 rounded-full border border-rose-500/40 bg-rose-950/60 px-3 py-1 text-xs text-rose-200">
        <span className="h-2 w-2 rounded-full bg-rose-400" />
        Backend offline ({error ?? "unreachable"})
      </span>
    );
  }

  const ready = backendHealth.status === "ready" || backendHealth.status === "ok";

  return (
    <span
      className={`inline-flex items-center gap-2 rounded-full border px-3 py-1 text-xs ${
        ready
          ? "border-emerald-500/40 bg-emerald-950/60 text-emerald-200"
          : "border-amber-500/40 bg-amber-950/60 text-amber-200"
      }`}
    >
      <span
        className={`h-2 w-2 rounded-full ${ready ? "bg-emerald-400" : "bg-amber-400"}`}
      />
      API: {backendHealth.status.toUpperCase()}
    </span>
  );
}
