# Project Overview and Architectural Decisions

## Goal
Build a local OTLP server ("AI-Monitor-Local") to collect Generative AI telemetry (tokens, latencies, model details) and visualize them in a GitHub-inspired deterministic dashboard.

## Architectural Decisions

**1. Language & Framework (Rust / Axum):**
Chosen for safety, high performance, and minimal memory footprint. Handled by `tokio` for async scaling and `tower` for HTTP middleware (CORS, Static Files).

**2. Database Schema (PostgreSQL):**
- **BIGINT Identity:** Used `BIGINT GENERATED ALWAYS AS IDENTITY` instead of UUID for sequence performance and to reduce B+ tree fragmentation as traces stream in efficiently.
- **Stored Values:** Created a `total_tokens` column that computes automatically inside the database (`prompt_tokens + completion_tokens`), reducing backend computation burden.
- **JSONB for flexibility:** Standard OTel traces define unstructured attributes and events, which we keep in `JSONB` for robust downstream filtering.

**3. Test Strategy:**
- Kept SQL queries dynamic logic clean.
- DB tests make real connections against `localhost`, gracefully skipping if no `DATABASE_URL` is found.

**4. Frontend Logic:**
- Strict dependency-free methodology implemented using Vanilla HTML/JS, with just one exception (`Chart.js`) for the time-series visualization.
- GitHub styling using monochromatic elements, subtle blues, border-radius of 6px, and Inter font.
