import { CodingWorkspaceShell } from "@/components/coding/CodingWorkspaceShell";

export default function CodingPage() {
  return (
    <section className="space-y-6">
      <h1 className="text-2xl font-bold">Coding Practice</h1>
      <CodingWorkspaceShell />
    </section>
  );
}
