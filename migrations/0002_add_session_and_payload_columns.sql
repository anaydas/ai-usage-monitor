-- Add extra columns for session tracking and payload storage
ALTER TABLE ai_obs.telemetry_records 
ADD COLUMN IF NOT EXISTS session_id TEXT,
ADD COLUMN IF NOT EXISTS is_main_interaction BOOLEAN DEFAULT FALSE,
ADD COLUMN IF NOT EXISTS raw_payload JSONB;
