export interface HealthStatus {
  status: "ok" | "ready" | "degraded" | string;
  service: string;
  environment?: string;
  version?: string;
  timestamp: string;
  uptime_seconds?: number;
  dependencies?: {
    mongodb: { status: string; error?: string };
    redis: { status: string; error?: string };
  };
}
