import Link from "next/link";
import type { ReactNode } from "react";
import { HealthBadge } from "@/components/ui/HealthBadge";

const navItems = [
  { href: "/dashboard", label: "Dashboard" },
  { href: "/learning", label: "Learning" },
  { href: "/questions", label: "Questions" },
  { href: "/coding", label: "Coding" },
  { href: "/mock-interview", label: "Mock Interview" },
  { href: "/resume", label: "Resume" },
  { href: "/analytics", label: "Analytics" },
];

export default function DashboardLayout({ children }: { children: ReactNode }) {
  return (
    <div className="min-h-screen bg-slate-950 text-slate-100">
      <header className="border-b border-slate-800 bg-slate-900/80 px-6 py-4">
        <div className="mx-auto flex max-w-7xl items-center justify-between gap-4">
          <Link href="/" className="text-lg font-bold tracking-tight text-white">
            InterviewIQ
          </Link>
          <nav className="hidden items-center gap-5 text-sm text-slate-300 md:flex">
            {navItems.map((item) => (
              <Link key={item.href} href={item.href} className="hover:text-white">
                {item.label}
              </Link>
            ))}
          </nav>
          <HealthBadge />
        </div>
      </header>
      <main className="mx-auto max-w-7xl p-6">{children}</main>
    </div>
  );
}
