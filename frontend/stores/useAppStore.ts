"use client";

import { create } from "zustand";
import type { HealthStatus } from "@/types";

interface AppStoreState {
  sidebarOpen: boolean;
  backendHealth: HealthStatus | null;
  setSidebarOpen: (open: boolean) => void;
  toggleSidebar: () => void;
  setBackendHealth: (health: HealthStatus | null) => void;
}

export const useAppStore = create<AppStoreState>((set) => ({
  sidebarOpen: true,
  backendHealth: null,
  setSidebarOpen: (open) => set({ sidebarOpen: open }),
  toggleSidebar: () => set((state) => ({ sidebarOpen: !state.sidebarOpen })),
  setBackendHealth: (backendHealth) => set({ backendHealth }),
}));
