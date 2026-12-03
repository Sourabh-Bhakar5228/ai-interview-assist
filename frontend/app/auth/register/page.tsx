"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { useForm } from "react-hook-form";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { api } from "@/services/api";
import { useAtsStore } from "@/stores/useAtsStore";
import { useAuthStore } from "@/stores/useAuthStore";

interface RegisterForm {
  name: string;
  email: string;
  password: string;
  target_role?: string;
}

export default function AuthRegisterPage() {
  const router = useRouter();
  const { setSession } = useAuthStore();
  const { sessionToken, uploadedResume, hydrateTemp, clearTemp } = useAtsStore();
  const [error, setError] = useState<string | null>(null);

  const {
    register,
    handleSubmit,
    setValue,
    formState: { errors, isSubmitting },
  } = useForm<RegisterForm>();

  useEffect(() => {
    hydrateTemp();
  }, [hydrateTemp]);

  useEffect(() => {
    if (uploadedResume?.candidate_name) {
      setValue("name", uploadedResume.candidate_name);
    }
    if (uploadedResume?.candidate_email) {
      setValue("email", uploadedResume.candidate_email);
    }
  }, [uploadedResume, setValue]);

  const onSubmit = async (data: RegisterForm) => {
    setError(null);
    try {
      const auth = await api.register({
        name: data.name.trim(),
        email: data.email.trim(),
        password: data.password,
        target_role: data.target_role?.trim() || undefined,
      });
      setSession(auth.access_token, auth.user);

      if (sessionToken) {
        try {
          await api.claimTemporaryResume(sessionToken);
          clearTemp();
        } catch {
          // Non-fatal if session already expired
        }
      }
      router.push("/dashboard");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Registration failed");
    }
  };

  return (
    <main className="flex min-h-screen items-center justify-center bg-slate-950 p-6 text-slate-100">
      <div className="w-full max-w-md space-y-6 rounded-2xl border border-slate-800 bg-slate-900 p-8">
        <div>
          <h1 className="text-2xl font-bold text-white">Create Your InterviewIQ Account</h1>
          <p className="mt-1 text-xs text-slate-400">
            {sessionToken
              ? "Your uploaded resume & ATS report will attach automatically after registration."
              : "Start personalized AI interview preparation."}
          </p>
        </div>

        {error && <ErrorAlert message={error} />}

        <form onSubmit={handleSubmit(onSubmit)} className="space-y-4">
          <div>
            <label className="block text-xs font-medium text-slate-300">Full Name</label>
            <input
              {...register("name", { required: "Name is required", minLength: 2 })}
              className="mt-1 w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
            />
            {errors.name && <p className="mt-1 text-xs text-rose-400">{errors.name.message}</p>}
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-300">Email</label>
            <input
              type="email"
              {...register("email", { required: "Email is required" })}
              className="mt-1 w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
            />
            {errors.email && <p className="mt-1 text-xs text-rose-400">{errors.email.message}</p>}
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-300">Password</label>
            <input
              type="password"
              {...register("password", {
                required: "Password is required",
                minLength: { value: 8, message: "Minimum 8 characters" },
              })}
              className="mt-1 w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
            />
            {errors.password && (
              <p className="mt-1 text-xs text-rose-400">{errors.password.message}</p>
            )}
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-300">
              Target Job Role (optional)
            </label>
            <input
              {...register("target_role")}
              placeholder="e.g. Senior Rust Engineer"
              className="mt-1 w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
            />
          </div>

          <button
            type="submit"
            disabled={isSubmitting}
            className="w-full rounded-lg bg-indigo-600 py-2.5 text-sm font-semibold text-white hover:bg-indigo-500 disabled:opacity-50"
          >
            {isSubmitting ? "Creating account..." : "Create Account & Continue"}
          </button>
        </form>

        <p className="text-center text-xs text-slate-400">
          Already registered?{" "}
          <Link href="/auth/login" className="text-indigo-400 hover:underline">
            Sign in
          </Link>
        </p>
      </div>
    </main>
  );
}
