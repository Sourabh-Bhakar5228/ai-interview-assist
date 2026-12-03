import { InterviewSessionShell } from "@/components/interview/InterviewSessionShell";

export default function LiveInterviewPage() {
  return (
    <main className="min-h-screen bg-slate-950 p-6 text-slate-100">
      <div className="mx-auto max-w-5xl space-y-6">
        <h1 className="text-2xl font-bold">Live Interview Session</h1>
        <InterviewSessionShell />
      </div>
    </main>
  );
}
