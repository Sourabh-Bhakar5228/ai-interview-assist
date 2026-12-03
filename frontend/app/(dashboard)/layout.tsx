"use client";

import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { Suspense, useState, type ReactNode } from "react";
import { HealthBadge } from "@/components/ui/HealthBadge";
import { ProtectedRoute } from "@/components/ui/ProtectedRoute";
import { ThemeToggle } from "@/components/ui/ThemeToggle";
import { api } from "@/services/api";
import { useAppStore } from "@/stores/useAppStore";
import { useAuthStore } from "@/stores/useAuthStore";

const navItems = [
  { href: "/dashboard", label: "Dashboard" },
  { href: "/learning", label: "Learning Roadmap" },
  { href: "/questions", label: "Question Bank" },
  { href: "/evaluator", label: "Answer Evaluator" },
  { href: "/coding", label: "Coding Interview" },
  { href: "/mock-interview", label: "Mock Interview" },
  { href: "/interview", label: "Voice/Video Room" },
  { href: "/resume", label: "Resume Analyzer" },
  { href: "/analytics", label: "Analytics" },
  { href: "/profile", label: "Profile & Settings" },
];

function DashboardSidebar({
  mobileOpen,
  onNavigate,
}: {
  mobileOpen: boolean;
  onNavigate: () => void;
}) {
  const pathname = usePathname();

  return (
    <aside className={`${mobileOpen ? "block" : "hidden"} w-60 shrink-0 space-y-1 md:block`}>
      {navItems.map((item) => {
        const active = pathname === item.href || pathname.startsWith(`${item.href}/`);
        return (
          <Link
            key={item.href}
            href={item.href}
            onClick={onNavigate}
            className={`block rounded-lg px-3 py-2 text-sm font-medium transition ${
              active
                ? "bg-indigo-600 text-white"
                : "text-slate-400 hover:bg-slate-900/60 hover:text-white"
            }`}
          >
            {item.label}
          </Link>
        );
      })}
    </aside>
  );
}

export default function DashboardLayout({ children }: { children: ReactNode }) {
  const router = useRouter();
  const { theme } = useAppStore();
  const { user, clearSession } = useAuthStore();
  const [mobileOpen, setMobileOpen] = useState(false);

  const handleLogout = async () => {
    try {
      await api.logout();
    } catch {
      // Clear local session regardless
    }
    clearSession();
    router.push("/login");
  };

  return (
    <ProtectedRoute>
      <div
        className={`min-h-screen transition-colors ${
          theme === "dark"
            ? "bg-slate-950 text-slate-100"
            : "bg-slate-50 text-slate-900"
        }`}
      >
        <header className="sticky top-0 z-20 border-b border-slate-800/80 bg-slate-900/90 px-4 py-3 text-slate-100 backdrop-blur sm:px-6">
          <div className="mx-auto flex max-w-7xl items-center justify-between gap-4">
            <div className="flex items-center gap-3">
              <button
                type="button"
                onClick={() => setMobileOpen((v) => !v)}
                className="rounded-lg border border-slate-700 px-2.5 py-1 text-xs md:hidden"
              >
                Menu
              </button>
              <Link href="/dashboard" className="text-lg font-bold tracking-tight text-white">
                InterviewIQ
              </Link>
            </div>

            <div className="flex items-center gap-3">
              <HealthBadge />
              <ThemeToggle />
              {user && (
                <span className="hidden text-xs text-slate-300 sm:inline">{user.name}</span>
              )}
              <button
                type="button"
                onClick={handleLogout}
                className="rounded-lg border border-slate-700 px-2.5 py-1 text-xs text-slate-300 hover:bg-slate-800"
              >
                Sign out
              </button>
            </div>
          </div>
        </header>

        <div className="mx-auto flex max-w-7xl gap-6 px-4 py-6 sm:px-6">
          <Suspense fallback={<aside className="hidden w-60 shrink-0 md:block" />}>
            <DashboardSidebar
              mobileOpen={mobileOpen}
              onNavigate={() => setMobileOpen(false)}
            />
          </Suspense>

          <main className="min-w-0 flex-1">{children}</main>
        </div>
      </div>
    </ProtectedRoute>
  );
}
