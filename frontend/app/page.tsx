import Link from "next/link";
import { HealthBadge } from "@/components/ui/HealthBadge";

const features = [
  {
    title: "AI Answer Evaluator",
    description:
      "6-criterion scoring with missing concepts, corrected answers, and personalized weakness tracking.",
  },
  {
    title: "Sandboxed Coding Platform",
    description:
      "Monaco Editor with Docker-isolated execution for JavaScript, TypeScript, Python, and Rust.",
  },
  {
    title: "Real-Time Mock Interviews",
    description:
      "Text, voice, and WebRTC video interviews with dynamic follow-up questions and performance reports.",
  },
  {
    title: "Resume & JD Analyzer",
    description:
      "Upload PDF/DOCX resumes to uncover skill gaps and generate role-specific interview questions.",
  },
];

export default function HomePage() {
  return (
    <main className="min-h-screen bg-slate-950 text-slate-100">
      <header className="mx-auto flex max-w-6xl items-center justify-between px-6 py-5">
        <span className="text-xl font-bold tracking-tight text-white">InterviewIQ</span>
        <div className="flex items-center gap-3">
          <HealthBadge />
          <Link
            href="/login"
            className="rounded-lg border border-slate-700 px-4 py-1.5 text-sm text-slate-200 hover:bg-slate-900"
          >
            Sign In
          </Link>
          <Link
            href="/register"
            className="rounded-lg bg-indigo-600 px-4 py-1.5 text-sm font-medium text-white hover:bg-indigo-500"
          >
            Get Started
          </Link>
        </div>
      </header>

      <section className="mx-auto max-w-5xl px-6 py-16 text-center">
        <h1 className="text-4xl font-extrabold tracking-tight text-white sm:text-6xl">
          Master Technical Interviews with AI Precision
        </h1>
        <p className="mx-auto mt-5 max-w-2xl text-base text-slate-400 sm:text-lg">
          Practice curated questions, get Gemini-powered answer feedback, solve coding challenges in
          isolated sandboxes, and run live mock interviews.
        </p>
        <div className="mt-8 flex flex-wrap justify-center gap-4">
          <Link
            href="/register"
            className="rounded-xl bg-indigo-600 px-6 py-3 text-sm font-semibold text-white transition hover:bg-indigo-500"
          >
            Start Free Preparation
          </Link>
          <Link
            href="/dashboard"
            className="rounded-xl border border-slate-700 bg-slate-900 px-6 py-3 text-sm font-semibold text-slate-200 transition hover:bg-slate-800"
          >
            Open Dashboard
          </Link>
        </div>
      </section>

      <section className="mx-auto grid max-w-6xl grid-cols-1 gap-6 px-6 pb-20 sm:grid-cols-2 lg:grid-cols-4">
        {features.map((f) => (
          <div
            key={f.title}
            className="rounded-2xl border border-slate-800 bg-slate-900/60 p-6 transition hover:border-indigo-500/50"
          >
            <h2 className="text-base font-semibold text-white">{f.title}</h2>
            <p className="mt-2 text-sm text-slate-400">{f.description}</p>
          </div>
        ))}
      </section>
    </main>
  );
}
