"use client";

import {
  BarChart3,
  BookOpen,
  Code2,
  FileSearch,
  LayoutDashboard,
  MessageSquareCheck,
  Mic,
  Route,
  Settings,
  Video,
} from "lucide-react";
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
  { href: "/dashboard", label: "Dashboard", icon: LayoutDashboard },
  { href: "/learning", label: "Learning Roadmap", icon: Route },
  { href: "/questions", label: "Question Bank", icon: BookOpen },
  { href: "/evaluator", label: "Answer Evaluator", icon: MessageSquareCheck },
  { href: "/coding", label: "Coding Interview", icon: Code2 },
  { href: "/mock-interview", label: "Mock Interview", icon: Mic },
  { href: "/interview", label: "Voice/Video Room", icon: Video },
  { href: "/resume", label: "Resume Analyzer", icon: FileSearch },
  { href: "/analytics", label: "Analytics", icon: BarChart3 },
  { href: "/profile", label: "Profile & Settings", icon: Settings },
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
        const Icon = item.icon;
        const active = pathname === item.href || pathname.startsWith(`${item.href}/`);
        return (
          <Link
            key={item.href}
            href={item.href}
            onClick={onNavigate}
            className={`flex items-center gap-2.5 rounded-lg px-3 py-2 text-sm font-medium transition ${
              active
                ? "bg-indigo-600 text-white shadow-sm shadow-indigo-500/20"
                : "text-slate-400 hover:bg-slate-900/60 hover:text-white"
            }`}
          >
            <Icon className="h-4 w-4 shrink-0" />
            <span>{item.label}</span>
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
