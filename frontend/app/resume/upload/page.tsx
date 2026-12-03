"use client";

import { motion } from "framer-motion";
import { FileText, ShieldCheck, UploadCloud } from "lucide-react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState, type DragEvent } from "react";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { api } from "@/services/api";
import { useAtsStore } from "@/stores/useAtsStore";

const MAX_BYTES = 5 * 1024 * 1024;

export default function ResumeUploadPage() {
  const router = useRouter();
  const { setUploadedResume } = useAtsStore();
  const [dragging, setDragging] = useState(false);
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [progress, setProgress] = useState(0);
  const [uploading, setUploading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const validateFile = (file: File): string | null => {
    const lower = file.name.toLowerCase();
    if (!lower.endsWith(".pdf") && !lower.endsWith(".docx")) {
      return "Only PDF and DOCX files are supported.";
    }
    if (file.size === 0) {
      return "The selected file is empty.";
    }
    if (file.size > MAX_BYTES) {
      return "File size exceeds the 5 MB limit.";
    }
    return null;
  };

  const handleFile = (file: File | null) => {
    if (!file) return;
    const validationError = validateFile(file);
    if (validationError) {
      setError(validationError);
      setSelectedFile(null);
      return;
    }
    setError(null);
    setSelectedFile(file);
  };

  const onDrop = (e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setDragging(false);
    const file = e.dataTransfer.files?.[0] ?? null;
    handleFile(file);
  };

  const handleUpload = async () => {
    if (!selectedFile) {
      setError("Please select a PDF or DOCX resume first.");
      return;
    }
    setUploading(true);
    setProgress(0);
    setError(null);
    try {
      const result = await api.uploadResumeWithProgress(selectedFile, setProgress);
      setUploadedResume(result);
      router.push("/resume/analysis");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Upload failed");
    } finally {
      setUploading(false);
    }
  };

  return (
    <main className="min-h-screen bg-slate-950 px-6 py-14 text-slate-100">
      <motion.div
        initial={{ opacity: 0, y: 16 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.35 }}
        className="mx-auto max-w-2xl space-y-6"
      >
        <div className="flex items-center justify-between">
          <Link href="/" className="text-sm font-bold text-white">
            InterviewIQ
          </Link>
          <span className="inline-flex items-center gap-1.5 rounded-full border border-emerald-500/30 bg-emerald-950/50 px-3 py-1 text-xs text-emerald-300">
            <ShieldCheck className="h-3.5 w-3.5" />
            Private & Encrypted • No Login Required
          </span>
        </div>

        <div>
          <h1 className="text-3xl font-bold text-white">Upload Your Resume</h1>
          <p className="mt-1 text-sm text-slate-400">
            Drag and drop your PDF or DOCX resume (max 5 MB) for instant parsing and ATS screening.
          </p>
        </div>

        {error && <ErrorAlert message={error} />}

        <motion.div
          animate={{ scale: dragging ? 1.02 : 1 }}
          transition={{ type: "spring", stiffness: 300, damping: 24 }}
          onDragOver={(e) => {
            e.preventDefault();
            setDragging(true);
          }}
          onDragLeave={() => setDragging(false)}
          onDrop={onDrop}
          className={`flex flex-col items-center justify-center rounded-2xl border-2 border-dashed p-10 text-center transition ${
            dragging
              ? "border-indigo-500 bg-indigo-950/25"
              : "border-slate-700 bg-slate-900/50"
          }`}
        >
          <div className="mb-3 rounded-full bg-indigo-600/15 p-3 text-indigo-400">
            {selectedFile ? <FileText className="h-6 w-6" /> : <UploadCloud className="h-6 w-6" />}
          </div>
          <p className="text-sm font-medium text-white">
            {selectedFile ? selectedFile.name : "Drop your PDF or DOCX resume here"}
          </p>
          <p className="mt-1 text-xs text-slate-400">
            {selectedFile
              ? `${(selectedFile.size / 1024).toFixed(1)} KB`
              : "Or click below to browse files"}
          </p>
          <label className="mt-4 cursor-pointer rounded-lg border border-slate-700 bg-slate-800 px-4 py-2 text-xs font-medium text-white transition hover:bg-slate-700">
            Choose File
            <input
              type="file"
              accept=".pdf,.docx"
              className="hidden"
              onChange={(e) => handleFile(e.target.files?.[0] ?? null)}
            />
          </label>
        </motion.div>

        {uploading && (
          <div className="space-y-1">
            <div className="flex justify-between text-xs text-slate-400">
              <span>Uploading & parsing resume...</span>
              <span>{progress}%</span>
            </div>
            <div className="h-2 overflow-hidden rounded-full bg-slate-800">
              <motion.div
                className="h-full bg-indigo-500"
                initial={{ width: 0 }}
                animate={{ width: `${progress}%` }}
                transition={{ duration: 0.2 }}
              />
            </div>
          </div>
        )}

        <button
          type="button"
          disabled={!selectedFile || uploading}
          onClick={handleUpload}
          className="w-full rounded-xl bg-indigo-600 py-3 text-sm font-semibold text-white transition hover:bg-indigo-500 disabled:opacity-50"
        >
          {uploading ? "Analyzing Resume..." : "Upload & Continue to ATS Analysis"}
        </button>
      </motion.div>
    </main>
  );
}
