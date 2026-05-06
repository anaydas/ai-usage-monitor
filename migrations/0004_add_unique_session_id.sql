-- Add unique constraint on session_id to allow upserts and prevent duplicates from periodic updates
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'unique_session_id'
    ) THEN
        ALTER TABLE ai_obs.telemetry_records ADD CONSTRAINT unique_session_id UNIQUE (session_id);
    END IF;
END $$;
