"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { useForm } from "react-hook-form";
import { ErrorAlert } from "@/components/ui/ErrorAlert";
import { api } from "@/services/api";
import { useAtsStore } from "@/stores/useAtsStore";
import { useAuthStore } from "@/stores/useAuthStore";

interface LoginForm {
  email: string;
  password: string;
}

export default function AuthLoginPage() {
  const router = useRouter();
  const { setSession } = useAuthStore();
  const { sessionToken, hydrateTemp, clearTemp } = useAtsStore();
  const [error, setError] = useState<string | null>(null);

  const {
    register,
    handleSubmit,
    formState: { errors, isSubmitting },
  } = useForm<LoginForm>();

  useEffect(() => {
    hydrateTemp();
  }, [hydrateTemp]);

  const onSubmit = async (data: LoginForm) => {
    setError(null);
    try {
      const auth = await api.login({
        email: data.email.trim(),
        password: data.password,
      });
      setSession(auth.access_token, auth.user);

      if (sessionToken) {
        try {
          await api.claimTemporaryResume(sessionToken);
          clearTemp();
        } catch {
          // Non-fatal if session expired
        }
      }
      router.push("/dashboard");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Login failed");
    }
  };

  return (
    <main className="flex min-h-screen items-center justify-center bg-slate-950 p-6 text-slate-100">
      <div className="w-full max-w-md space-y-6 rounded-2xl border border-slate-800 bg-slate-900 p-8">
        <div>
          <h1 className="text-2xl font-bold text-white">Sign in to InterviewIQ</h1>
          <p className="mt-1 text-xs text-slate-400">
            {sessionToken
              ? "Sign in to attach your temporary resume & ATS report to your account."
              : "Access your interview preparation dashboard."}
          </p>
        </div>

        {error && <ErrorAlert message={error} />}

        <form onSubmit={handleSubmit(onSubmit)} className="space-y-4">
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
              {...register("password", { required: "Password is required" })}
              className="mt-1 w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white"
            />
            {errors.password && (
              <p className="mt-1 text-xs text-rose-400">{errors.password.message}</p>
            )}
          </div>

          <button
            type="submit"
            disabled={isSubmitting}
            className="w-full rounded-lg bg-indigo-600 py-2.5 text-sm font-semibold text-white hover:bg-indigo-500 disabled:opacity-50"
          >
            {isSubmitting ? "Signing in..." : "Sign In"}
          </button>
        </form>

        <p className="text-center text-xs text-slate-400">
          Need an account?{" "}
          <Link href="/auth/register" className="text-indigo-400 hover:underline">
            Register
          </Link>
        </p>
      </div>
    </main>
  );
}
