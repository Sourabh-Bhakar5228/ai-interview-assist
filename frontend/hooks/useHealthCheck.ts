"use client";

import { useEffect, useState } from "react";
import { api } from "@/services/api";
import { useAppStore } from "@/stores/useAppStore";

export function useHealthCheck() {
  const { backendHealth, setBackendHealth } = useAppStore();
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    api
      .getReadiness()
      .then((data) => {
        if (!active) return;
        setBackendHealth(data);
        setError(null);
      })
      .catch((err: unknown) => {
        if (!active) return;
        setError(err instanceof Error ? err.message : "Backend unreachable");
      })
      .finally(() => {
        if (active) setLoading(false);
      });

    return () => {
      active = false;
    };
  }, [setBackendHealth]);

  return { backendHealth, loading, error };
}
