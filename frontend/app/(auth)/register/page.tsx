export default function RegisterPage() {
  return (
    <main className="flex min-h-screen items-center justify-center bg-slate-950 p-6 text-slate-100">
      <div className="w-full max-w-md rounded-2xl border border-slate-800 bg-slate-900 p-8">
        <h1 className="text-2xl font-bold">Create your InterviewIQ account</h1>
        <p className="mt-2 text-sm text-slate-400">
          Registration flow will connect to <code>/api/v1/auth</code>.
        </p>
      </div>
    </main>
  );
}
