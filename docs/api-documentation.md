# InterviewIQ API Documentation

Base URL (local): `http://localhost:8080`

## Health Endpoints

### `GET /health` (also `GET /api/v1/health`)
Liveness probe returning service metadata and uptime.

**Response `200 OK`:**
```json
{
  "status": "ok",
  "service": "InterviewIQ",
  "environment": "development",
  "version": "0.1.0",
  "timestamp": "2026-12-03T07:30:00Z",
  "uptime_seconds": 12
}
```

### `GET /health/ready` (also `GET /api/v1/health/ready`)
Readiness probe verifying MongoDB (`ping`) and Redis (`PING`) connectivity.

**Response `200 OK` (or `503 Service Unavailable` when degraded):**
```json
{
  "status": "ready",
  "service": "InterviewIQ",
  "timestamp": "2026-12-03T07:30:00Z",
  "dependencies": {
    "mongodb": { "status": "up" },
    "redis": { "status": "up" }
  }
}
```

## Module Status Endpoints (`/api/v1/*`)

- `GET /api/v1/auth/status`
- `GET /api/v1/users/status`
- `GET /api/v1/questions/status`
- `GET /api/v1/answers/status`
- `GET /api/v1/coding/status`
- `GET /api/v1/interviews/status`
- `GET /api/v1/resumes/status`
- `GET /api/v1/analytics/status`
