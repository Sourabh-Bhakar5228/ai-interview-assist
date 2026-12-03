"use client";

import { create } from "zustand";
import { api } from "@/services/api";
import type { UserProfile } from "@/types";

interface AuthState {
  user: UserProfile | null;
  accessToken: string | null;
  isHydrated: boolean;
  hydrate: () => Promise<void>;
  setSession: (token: string, user: UserProfile) => void;
  clearSession: () => void;
  refreshUser: () => Promise<void>;
}

const TOKEN_KEY = "interviewiq_token";

export const useAuthStore = create<AuthState>((set, get) => ({
  user: null,
  accessToken: null,
  isHydrated: false,

  hydrate: async () => {
    if (typeof window === "undefined") {
      set({ isHydrated: true });
      return;
    }
    const token = localStorage.getItem(TOKEN_KEY);
    if (!token) {
      set({ user: null, accessToken: null, isHydrated: true });
      return;
    }

    try {
      const user = await api.getMe(token);
      set({ user, accessToken: token, isHydrated: true });
    } catch {
      localStorage.removeItem(TOKEN_KEY);
      set({ user: null, accessToken: null, isHydrated: true });
    }
  },

  setSession: (accessToken, user) => {
    if (typeof window !== "undefined") {
      localStorage.setItem(TOKEN_KEY, accessToken);
    }
    set({ accessToken, user, isHydrated: true });
  },

  clearSession: () => {
    if (typeof window !== "undefined") {
      localStorage.removeItem(TOKEN_KEY);
    }
    set({ accessToken: null, user: null, isHydrated: true });
  },

  refreshUser: async () => {
    const token = get().accessToken;
    if (!token) return;
    const user = await api.getMe(token);
    set({ user });
  },
}));
