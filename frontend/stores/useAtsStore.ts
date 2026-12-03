"use client";

import { create } from "zustand";
import type { AtsReport, AtsResumeUploadResponse } from "@/types";

const SESSION_KEY = "interviewiq_temp_resume_session";
const RESUME_KEY = "interviewiq_temp_resume_data";
const REPORT_KEY = "interviewiq_temp_ats_report";

interface AtsStoreState {
  sessionToken: string | null;
  uploadedResume: AtsResumeUploadResponse | null;
  atsReport: AtsReport | null;
  hydrateTemp: () => void;
  setUploadedResume: (resume: AtsResumeUploadResponse) => void;
  setAtsReport: (report: AtsReport) => void;
  clearTemp: () => void;
}

export const useAtsStore = create<AtsStoreState>((set) => ({
  sessionToken: null,
  uploadedResume: null,
  atsReport: null,

  hydrateTemp: () => {
    if (typeof window === "undefined") return;
    try {
      const token = localStorage.getItem(SESSION_KEY);
      const rawResume = localStorage.getItem(RESUME_KEY);
      const rawReport = localStorage.getItem(REPORT_KEY);
      set({
        sessionToken: token,
        uploadedResume: rawResume ? (JSON.parse(rawResume) as AtsResumeUploadResponse) : null,
        atsReport: rawReport ? (JSON.parse(rawReport) as AtsReport) : null,
      });
    } catch {
      // Ignore corrupted local storage
    }
  },

  setUploadedResume: (resume) => {
    if (typeof window !== "undefined") {
      if (resume.session_token) {
        localStorage.setItem(SESSION_KEY, resume.session_token);
      }
      localStorage.setItem(RESUME_KEY, JSON.stringify(resume));
    }
    set((s) => ({
      uploadedResume: resume,
      sessionToken: resume.session_token ?? s.sessionToken,
    }));
  },

  setAtsReport: (report) => {
    if (typeof window !== "undefined") {
      localStorage.setItem(REPORT_KEY, JSON.stringify(report));
    }
    set({ atsReport: report });
  },

  clearTemp: () => {
    if (typeof window !== "undefined") {
      localStorage.removeItem(SESSION_KEY);
      localStorage.removeItem(RESUME_KEY);
      localStorage.removeItem(REPORT_KEY);
    }
    set({ sessionToken: null, uploadedResume: null, atsReport: null });
  },
}));
