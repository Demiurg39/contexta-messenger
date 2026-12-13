-- Stage 3: add rotating color_idx (0..8) column for semantic threads

ALTER TABLE threads
    ADD COLUMN IF NOT EXISTS color_idx INTEGER NOT NULL DEFAULT 0
        CHECK (color_idx >= 0 AND color_idx < 8);
