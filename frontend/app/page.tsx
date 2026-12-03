import Link from "next/link";
import { HealthBadge } from "@/components/ui/HealthBadge";

export default function HomePage() {
  return (
    <main className="flex min-h-screen flex-col items-center justify-center bg-slate-950 px-6 py-16 text-slate-100">
      <div className="w-full max-w-3xl space-y-8 text-center">
        <div className="flex justify-center">
          <HealthBadge />
        </div>

        <h1 className="text-4xl font-extrabold tracking-tight sm:text-5xl">
          InterviewIQ
        </h1>
        <p className="mx-auto max-w-xl text-base text-slate-400 sm:text-lg">
          Production-oriented AI interview preparation platform powered by Next.js,
          Rust (Axum), MongoDB, Redis, and Google Gemini.
        </p>

        <div className="flex flex-wrap items-center justify-center gap-4">
          <Link
            href="/dashboard"
            className="rounded-lg bg-indigo-600 px-5 py-2.5 text-sm font-medium text-white transition hover:bg-indigo-500"
          >
            Open Dashboard
          </Link>
          <Link
            href="/login"
            className="rounded-lg border border-slate-700 bg-slate-900 px-5 py-2.5 text-sm font-medium text-slate-200 transition hover:bg-slate-800"
          >
            Sign In
          </Link>
        </div>
      </div>
    </main>
  );
}
