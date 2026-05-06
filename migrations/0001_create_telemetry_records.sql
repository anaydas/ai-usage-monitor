CREATE SCHEMA IF NOT EXISTS ai_obs;

CREATE TABLE IF NOT EXISTS ai_obs.telemetry_records (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    created_timestamp TIMESTAMPTZ NOT NULL DEFAULT now(),
    service_name TEXT NOT NULL,
    model_name TEXT NOT NULL,
    provider TEXT NOT NULL,
    prompt_tokens INTEGER DEFAULT 0,
    completion_tokens INTEGER DEFAULT 0,
    total_tokens INTEGER GENERATED ALWAYS AS (prompt_tokens + completion_tokens) STORED,
    latency_ms DOUBLE PRECISION,
    raw_attributes JSONB,
    content_events JSONB
);
