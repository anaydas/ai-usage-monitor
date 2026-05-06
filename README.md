# AI-Monitor-Local

A custom OTLP ingestor and dashboard tailored for Generative AI observability, built in Rust with Axum and SQLx.

## Features
- **OTLP Ingestion:** Implements `POST /v1/traces` to receive trace telemetry from GenAI applications and CLI tools.
- **Data Persistence:** Extracts prompt tokens, completion tokens, model names, and providers, storing them in PostgreSQL.
- **Local Dashboard:** A clean, Vanilla JS/HTML/CSS GitHub-styled interface to view trends, average latency, and historical traces.

## Requirements
- Rust (>= 1.70)
- PostgreSQL (or Docker)

## Setup and Running

1. **Start PostgreSQL:**
   You can easily spin up a database using the provided `docker-compose.yml`:
   ```bash
   docker compose up -d
   ```

2. **Configuration:**
   The project uses `dotenvy` to load environment variables from a `.env` file. A sample `.env` configuration:
   ```env
   DATABASE_URL=postgres://ai_monitor:password@localhost:5432/ai_monitor
   ```

3. **Database Migrations:**
   Migrations will run automatically when you start the Rust application (using `sqlx::migrate!`). Alternatively, you can use the `sqlx` CLI to run migrations manually.

4. **Start the Application:**
   ```bash
   cargo run
   ```
   The backend will start on `http://0.0.0.0:8080`.
   The dashboard is available at `http://localhost:8080/`.

## Running Tests
To run unit and database tests:
```bash
cargo test
```
*(Note: Ensure `DATABASE_URL` is properly configured or the DB test will be skipped without failing).*
