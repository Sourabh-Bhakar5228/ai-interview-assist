"use client";

import { create } from "zustand";
import type { HealthStatus } from "@/types";

interface AppStoreState {
  sidebarOpen: boolean;
  theme: "dark" | "light";
  backendHealth: HealthStatus | null;
  setSidebarOpen: (open: boolean) => void;
  toggleSidebar: () => void;
  toggleTheme: () => void;
  setBackendHealth: (health: HealthStatus | null) => void;
}

export const useAppStore = create<AppStoreState>((set) => ({
  sidebarOpen: true,
  theme: "dark",
  backendHealth: null,
  setSidebarOpen: (open) => set({ sidebarOpen: open }),
  toggleSidebar: () => set((state) => ({ sidebarOpen: !state.sidebarOpen })),
  toggleTheme: () =>
    set((state) => ({ theme: state.theme === "dark" ? "light" : "dark" })),
  setBackendHealth: (backendHealth) => set({ backendHealth }),
}));
