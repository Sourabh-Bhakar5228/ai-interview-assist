"use client";

import Editor from "@monaco-editor/react";
import { useEffect, useState } from "react";
import { api } from "@/services/api";
import type {
  CodeReviewFeedback,
  CodingLanguage,
  CodingProblem,
  CodingSubmission,
  RunCodeResult,
} from "@/types";

const LANGUAGES: { value: CodingLanguage; label: string }[] = [
  { value: "javascript", label: "JavaScript" },
  { value: "typescript", label: "TypeScript" },
  { value: "python", label: "Python" },
  { value: "rust", label: "Rust" },
];

const DEFAULT_SNIPPETS: Record<CodingLanguage, string> = {
  javascript: "const fs = require('fs');\nconst input = fs.readFileSync(0, 'utf8').trim();\nconsole.log(input);\n",
  typescript: "import * as fs from 'fs';\nconst input: string = fs.readFileSync(0, 'utf8').trim();\nconsole.log(input);\n",
  python: "import sys\nprint(sys.stdin.read().strip())\n",
  rust: "use std::io::{self, Read};\nfn main() {\n    let mut s = String::new();\n    io::stdin().read_to_string(&mut s).unwrap();\n    println!(\"{}\", s.trim());\n}\n",
};

export function CodingWorkspaceShell() {
  const [problems, setProblems] = useState<CodingProblem[]>([]);
  const [selectedProblem, setSelectedProblem] = useState<CodingProblem | null>(null);
  const [language, setLanguage] = useState<CodingLanguage>("javascript");
  const [code, setCode] = useState<string>(DEFAULT_SNIPPETS.javascript);
  const [customInput, setCustomInput] = useState<string>("");
  const [useCustomInput, setUseCustomInput] = useState<boolean>(false);

  const [runResult, setRunResult] = useState<RunCodeResult | null>(null);
  const [submission, setSubmission] = useState<CodingSubmission | null>(null);
  const [review, setReview] = useState<CodeReviewFeedback | null>(null);
  const [busyAction, setBusyAction] = useState<"run" | "submit" | "review" | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getCodingProblems()
      .then((res) => {
        setProblems(res.items);
        if (res.items.length > 0) {
          const first = res.items[0];
          setSelectedProblem(first);
          setCode(first.starter_code[language] ?? DEFAULT_SNIPPETS[language]);
        }
      })
      .catch(() => {
        // Backend may not be running in static preview
      });
  }, []);

  const handleLanguageChange = (nextLang: CodingLanguage) => {
    setLanguage(nextLang);
    if (selectedProblem?.starter_code[nextLang]) {
      setCode(selectedProblem.starter_code[nextLang]);
    } else {
      setCode(DEFAULT_SNIPPETS[nextLang]);
    }
  };

  const handleProblemSelect = (problemId: string) => {
    const found = problems.find((p) => p.id === problemId) ?? null;
    setSelectedProblem(found);
    setRunResult(null);
    setSubmission(null);
    setReview(null);
    if (found?.starter_code[language]) {
      setCode(found.starter_code[language]);
    }
  };

  const getToken = () =>
    typeof window !== "undefined" ? localStorage.getItem("interviewiq_token") ?? undefined : undefined;

  const handleRun = async () => {
    setBusyAction("run");
    setError(null);
    try {
      const res = await api.runCode(
        {
          problem_id: selectedProblem?.id,
          language,
          code,
          stdin: useCustomInput ? customInput : undefined,
        },
        getToken()
      );
      setRunResult(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Run failed");
    } finally {
      setBusyAction(null);
    }
  };

  const handleSubmit = async () => {
    if (!selectedProblem) {
      setError("Select a problem before submitting.");
      return;
    }
    setBusyAction("submit");
    setError(null);
    try {
      const res = await api.submitCode(
        { problem_id: selectedProblem.id, language, code },
        getToken()
      );
      setSubmission(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Submission failed");
    } finally {
      setBusyAction(null);
    }
  };

  const handleReview = async () => {
    setBusyAction("review");
    setError(null);
    try {
      const res = await api.reviewCode(
        {
          problem_id: selectedProblem?.id,
          language,
          code,
          problem_statement: selectedProblem?.statement,
        },
        getToken()
      );
      setReview(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : "AI review failed");
    } finally {
      setBusyAction(null);
    }
  };

  return (
    <div className="grid grid-cols-1 gap-6 lg:grid-cols-12">
      {/* Problem Statement & Sample Test Cases */}
      <div className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/60 p-5 lg:col-span-5">
        <div className="flex items-center justify-between gap-3">
          <select
            aria-label="Select problem"
            value={selectedProblem?.id ?? ""}
            onChange={(e) => handleProblemSelect(e.target.value)}
            className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-slate-100"
          >
            {problems.length === 0 ? (
              <option value="">Two Sum (Sample Sandbox)</option>
            ) : (
              problems.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.title} ({p.difficulty})
                </option>
              ))
            )}
          </select>
        </div>

        <div className="space-y-2">
          <h2 className="text-lg font-semibold text-white">
            {selectedProblem?.title ?? "Coding Challenge"}
          </h2>
          <p className="text-sm leading-relaxed text-slate-300">
            {selectedProblem?.statement ??
              "Write your solution in the Monaco editor and run against sample test cases or custom input."}
          </p>
        </div>

        {selectedProblem?.constraints && selectedProblem.constraints.length > 0 && (
          <div>
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
              Constraints
            </h3>
            <ul className="mt-1 list-disc space-y-1 pl-5 text-xs text-slate-300">
              {selectedProblem.constraints.map((c, idx) => (
                <li key={idx}>{c}</li>
              ))}
            </ul>
          </div>
        )}

        {selectedProblem?.sample_test_cases && selectedProblem.sample_test_cases.length > 0 && (
          <div className="space-y-2">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
              Sample Test Cases
            </h3>
            {selectedProblem.sample_test_cases.map((tc, idx) => (
              <div
                key={idx}
                className="rounded-lg border border-slate-800 bg-slate-950 p-3 text-xs text-slate-300"
              >
                <div>
                  <span className="font-semibold text-slate-400">Input:</span>{" "}
                  <code>{tc.input}</code>
                </div>
                <div className="mt-1">
                  <span className="font-semibold text-slate-400">Expected:</span>{" "}
                  <code>{tc.expected_output}</code>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Monaco Editor, Controls, Results & AI Review */}
      <div className="space-y-4 lg:col-span-7">
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-900/60 p-3">
          <select
            aria-label="Select language"
            value={language}
            onChange={(e) => handleLanguageChange(e.target.value as CodingLanguage)}
            className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm text-slate-100"
          >
            {LANGUAGES.map((lang) => (
              <option key={lang.value} value={lang.value}>
                {lang.label}
              </option>
            ))}
          </select>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={handleRun}
              disabled={busyAction !== null}
              className="rounded-lg border border-slate-700 bg-slate-800 px-3.5 py-1.5 text-sm font-medium text-white hover:bg-slate-700 disabled:opacity-50"
            >
              {busyAction === "run" ? "Running..." : "Run Code"}
            </button>
            <button
              type="button"
              onClick={handleSubmit}
              disabled={busyAction !== null}
              className="rounded-lg bg-emerald-600 px-3.5 py-1.5 text-sm font-medium text-white hover:bg-emerald-500 disabled:opacity-50"
            >
              {busyAction === "submit" ? "Submitting..." : "Submit"}
            </button>
            <button
              type="button"
              onClick={handleReview}
              disabled={busyAction !== null}
              className="rounded-lg bg-indigo-600 px-3.5 py-1.5 text-sm font-medium text-white hover:bg-indigo-500 disabled:opacity-50"
            >
              {busyAction === "review" ? "Reviewing..." : "AI Review"}
            </button>
          </div>
        </div>

        <div className="overflow-hidden rounded-xl border border-slate-800">
          <Editor
            height="360px"
            theme="vs-dark"
            language={language}
            value={code}
            onChange={(val) => setCode(val ?? "")}
            options={{
              minimap: { enabled: false },
              fontSize: 14,
              scrollBeyondLastLine: false,
            }}
          />
        </div>

        {/* Custom Input */}
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
          <label className="flex items-center gap-2 text-xs font-medium text-slate-300">
            <input
              type="checkbox"
              checked={useCustomInput}
              onChange={(e) => setUseCustomInput(e.target.checked)}
            />
            Use Custom Input (stdin)
          </label>
          {useCustomInput && (
            <textarea
              value={customInput}
              onChange={(e) => setCustomInput(e.target.value)}
              rows={3}
              placeholder="Enter custom stdin..."
              className="mt-2 w-full rounded-lg border border-slate-700 bg-slate-950 p-2 font-mono text-xs text-slate-100"
            />
          )}
        </div>

        {error && (
          <div className="rounded-lg border border-rose-500/40 bg-rose-950/60 p-3 text-xs text-rose-200">
            {error}
          </div>
        )}

        {/* Execution / Submission Results */}
        {(runResult || submission) && (
          <div className="space-y-2 rounded-xl border border-slate-800 bg-slate-900/60 p-4">
            <h3 className="text-sm font-semibold text-white">Execution Results</h3>
            {submission && (
              <p className="text-xs text-slate-300">
                Status: <span className="font-semibold uppercase">{submission.status}</span> (
                {submission.passed_count}/{submission.total_count} passed in{" "}
                {submission.execution_time_ms}ms)
              </p>
            )}
            {runResult && (
              <div className="space-y-1 text-xs text-slate-300">
                {runResult.stdout && (
                  <pre className="rounded bg-slate-950 p-2 font-mono text-emerald-300">
                    {runResult.stdout}
                  </pre>
                )}
                {runResult.stderr && (
                  <pre className="rounded bg-slate-950 p-2 font-mono text-rose-300">
                    {runResult.stderr}
                  </pre>
                )}
              </div>
            )}
          </div>
        )}

        {/* AI Code Review Panel */}
        {review && (
          <div className="space-y-2 rounded-xl border border-indigo-500/30 bg-indigo-950/20 p-4 text-xs text-slate-200">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-semibold text-white">AI Code Review</h3>
              <span className="rounded bg-indigo-600 px-2 py-0.5 font-semibold">
                Readability: {review.readability_score}/100
              </span>
            </div>
            <p>{review.overall_summary}</p>
            <div className="grid grid-cols-2 gap-2 pt-1">
              <div className="rounded bg-slate-950/70 p-2">
                <span className="text-slate-400">Time:</span> {review.time_complexity}
              </div>
              <div className="rounded bg-slate-950/70 p-2">
                <span className="text-slate-400">Space:</span> {review.space_complexity}
              </div>
            </div>
            <p className="text-slate-300">{review.logic_analysis}</p>
          </div>
        )}
      </div>
    </div>
  );
}
