import { DashboardOverviewCard } from "@/components/dashboard/DashboardOverviewCard";

export default function DashboardPage() {
  return (
    <section className="space-y-6">
      <h1 className="text-2xl font-bold">Dashboard</h1>
      <DashboardOverviewCard />
    </section>
  );
}
