# InterviewIQ Architecture

## Overview

InterviewIQ is structured as a **modular monolith** monorepo with independent `frontend/` and `backend/` applications orchestrated via Docker Compose.

- **Frontend (`frontend/`)**: Next.js (App Router), TypeScript, Tailwind CSS, React, Zustand. Communicates strictly with the Rust backend over HTTP/WebSocket using `NEXT_PUBLIC_API_URL`. Zero secrets are exposed in the frontend.
- **Backend (`backend/`)**: Rust, Axum, Tokio, Serde, MongoDB Rust Driver, Redis (`ConnectionManager`), `tower-http` (CORS + tracing), and Google Gemini API client (`reqwest`).
- **Data Stores**:
  - **MongoDB**: Primary document store for users, questions, interviews, resumes, and analytics.
  - **Redis**: Session state, caching, rate-limiting, and real-time interview state.
- **Reverse Proxy (`infrastructure/nginx/`)**: Routes `/api/*` and `/health*` to the Axum backend and `/` to the Next.js frontend.

## Backend Module Layout

```
backend/src/
├── config/       # Environment-driven configuration
├── database/     # MongoDB and Redis connection managers
├── state/        # Centralized AppState shared across handlers
├── routes/       # Axum routers (/health, /api/v1/*)
├── handlers/     # HTTP & WebSocket request handlers
├── services/     # Domain business logic
├── repositories/ # Data access layer
├── models/       # MongoDB document models
├── schemas/      # Serde request/response DTOs
├── middleware/   # CORS and request middleware
├── ai/           # Google Gemini client, prompts, evaluators
├── interview/    # Live interview sessions, WebSocket, scoring
├── coding/       # Coding challenge execution & evaluation
├── analytics/    # Readiness & performance metrics
├── errors/       # Unified AppError -> HTTP JSON responses
└── utils/        # Structured tracing initialization
```
