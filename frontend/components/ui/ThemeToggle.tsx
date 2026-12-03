"use client";

import { useAppStore } from "@/stores/useAppStore";

export function ThemeToggle() {
  const { theme, toggleTheme } = useAppStore();
  return (
    <button
      type="button"
      onClick={toggleTheme}
      className="rounded-lg border border-slate-700 bg-slate-900 px-2.5 py-1 text-xs text-slate-200 transition hover:bg-slate-800"
    >
      {theme === "dark" ? "Light Mode" : "Dark Mode"}
    </button>
  );
}
