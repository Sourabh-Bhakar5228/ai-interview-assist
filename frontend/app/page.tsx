"use client";

import { motion } from "framer-motion";
import {
  ArrowRight,
  CheckCircle2,
  Code2,
  FileSearch,
  Mic,
  Sparkles,
  UploadCloud,
} from "lucide-react";
import Link from "next/link";
import { HealthBadge } from "@/components/ui/HealthBadge";
import { MotionCard } from "@/components/ui/MotionCard";

const features = [
  {
    icon: FileSearch,
    title: "Instant ATS Screening (No Login)",
    description:
      "Upload PDF or DOCX resumes to get General and Job-Specific ATS compatibility scores, matched keywords, and honest recommendations.",
  },
  {
    icon: Sparkles,
    title: "Company-Specific Preparation",
    description:
      "Paste any target job description to uncover skill gaps and generate tailored technical, project, and HR interview roadmaps.",
  },
  {
    icon: Code2,
    title: "Sandboxed Coding & AI Review",
    description:
      "Solve challenges in Monaco Editor with Docker-isolated execution for JavaScript, TypeScript, Python, and Rust.",
  },
  {
    icon: Mic,
    title: "Real-Time Voice & Video Interviews",
    description:
      "Practice live WebRTC mock interviews with AI follow-up questions, transcript scoring, and readiness analytics.",
  },
];

const workflowSteps = [
  "1. Upload PDF / DOCX (No Account)",
  "2. Run General or JD ATS Screening",
  "3. Register & Claim Automatically",
  "4. Launch AI Interview Prep",
];

export default function HomePage() {
  return (
    <main className="relative min-h-screen overflow-hidden bg-slate-950 text-slate-100">
      {/* Subtle animated gradient glow */}
      <div className="pointer-events-none absolute -top-40 left-1/2 h-96 w-[42rem] -translate-x-1/2 rounded-full bg-indigo-600/20 blur-3xl" />

      <header className="relative mx-auto flex max-w-6xl items-center justify-between px-6 py-5">
        <div className="flex items-center gap-2">
          <span className="flex h-8 w-8 items-center justify-center rounded-lg bg-indigo-600 text-sm font-bold text-white">
            IQ
          </span>
          <span className="text-xl font-bold tracking-tight text-white">InterviewIQ</span>
        </div>
        <div className="flex items-center gap-3">
          <HealthBadge />
          <Link
            href="/auth/login"
            className="rounded-lg border border-slate-700 px-4 py-1.5 text-sm text-slate-200 transition hover:bg-slate-900"
          >
            Sign In
          </Link>
          <Link
            href="/resume/upload"
            className="rounded-lg bg-indigo-600 px-4 py-1.5 text-sm font-medium text-white transition hover:bg-indigo-500"
          >
            Check ATS Score
          </Link>
        </div>
      </header>

      <section className="relative mx-auto max-w-5xl px-6 py-16 text-center">
        <motion.div
          initial={{ opacity: 0, y: 16 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.45 }}
        >
          <span className="inline-flex items-center gap-1.5 rounded-full border border-indigo-500/30 bg-indigo-950/50 px-3.5 py-1 text-xs font-medium text-indigo-300">
            <Sparkles className="h-3.5 w-3.5" />
            AI Resume Screening + Company-Specific Interview Preparation
          </span>
          <h1 className="mt-6 text-4xl font-extrabold tracking-tight text-white sm:text-6xl">
            Screen Your Resume. Ace the Interview.
          </h1>
          <p className="mx-auto mt-5 max-w-2xl text-base text-slate-400 sm:text-lg">
            Upload your PDF or DOCX resume without creating an account. Get an estimated ATS
            compatibility breakdown, compare against any job description, and launch personalized
            company-specific interview prep.
          </p>

          <div className="mt-9 flex flex-wrap justify-center gap-4">
            <Link
              href="/resume/upload"
              className="inline-flex items-center gap-2 rounded-xl bg-indigo-600 px-6 py-3.5 text-sm font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:scale-[1.02] hover:bg-indigo-500"
            >
              <UploadCloud className="h-4 w-4" />
              Upload Your Resume & Check ATS Score
            </Link>
            <Link
              href="/resume/analysis"
              className="inline-flex items-center gap-2 rounded-xl border border-slate-700 bg-slate-900 px-6 py-3.5 text-sm font-semibold text-slate-200 transition hover:bg-slate-800"
            >
              Check ATS Score
              <ArrowRight className="h-4 w-4" />
            </Link>
          </div>
        </motion.div>

        {/* Animated Workflow Strip */}
        <motion.div
          initial={{ opacity: 0, y: 12 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.45, delay: 0.15 }}
          className="mt-12 grid grid-cols-1 gap-3 rounded-2xl border border-slate-800/90 bg-slate-900/50 p-4 text-left sm:grid-cols-4"
        >
          {workflowSteps.map((step) => (
            <div key={step} className="flex items-center gap-2 text-xs text-slate-300">
              <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
              <span>{step}</span>
            </div>
          ))}
        </motion.div>
      </section>

      <section className="relative mx-auto grid max-w-6xl grid-cols-1 gap-6 px-6 pb-20 sm:grid-cols-2 lg:grid-cols-4">
        {features.map((f, idx) => {
          const Icon = f.icon;
          return (
            <MotionCard
              key={f.title}
              delay={0.08 * idx}
              className="rounded-2xl border border-slate-800 bg-slate-900/60 p-6 transition hover:border-indigo-500/50"
            >
              <div className="mb-3 inline-flex rounded-lg bg-indigo-600/15 p-2 text-indigo-400">
                <Icon className="h-5 w-5" />
              </div>
              <h2 className="text-base font-semibold text-white">{f.title}</h2>
              <p className="mt-2 text-sm text-slate-400">{f.description}</p>
            </MotionCard>
          );
        })}
      </section>
    </main>
  );
}
