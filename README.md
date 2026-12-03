# InterviewIQ

Production-oriented AI interview preparation platform built as a modular monolith monorepo.

## Tech Stack

- **Frontend:** Next.js (App Router), TypeScript, Tailwind CSS, React, Zustand
- **Backend:** Rust, Axum, Tokio, Serde, MongoDB Rust Driver, Redis
- **AI:** Google Gemini API (server-side only)
- **Infrastructure:** Docker, Docker Compose, Nginx

## Quick Start (Docker Compose)

1. Copy environment templates and set your `GEMINI_API_KEY` in `backend/.env`:
   ```bash
   cp backend/.env.example backend/.env
   cp frontend/.env.example frontend/.env.local
   ```
2. Start all services:
   ```bash
   docker compose -f infrastructure/docker-compose.yml up --build
   ```
3. Access:
   - Frontend: `http://localhost:3000` (or `http://localhost` via Nginx)
   - Backend API: `http://localhost:8080`
   - Health Check: `http://localhost:8080/health`
   - Readiness Check: `http://localhost:8080/health/ready`

## Local Development (Without Full Docker)

Start MongoDB & Redis via Docker:
```bash
docker compose -f infrastructure/docker-compose.yml up -d mongodb redis
```

Run backend:
```bash
cd backend
cargo run
```

Run frontend:
```bash
cd frontend
npm install
npm run dev
```
