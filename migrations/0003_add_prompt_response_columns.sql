-- Add prompt and response columns to telemetry_records
ALTER TABLE ai_obs.telemetry_records
ADD COLUMN IF NOT EXISTS prompt_text TEXT,
ADD COLUMN IF NOT EXISTS response_text TEXT;
