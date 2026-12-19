-- Stage A: Presence, Three-Layer Memory, Secret Isolation, Gender-Aware Twin & Feedback Loop

ALTER TABLE users
    ADD COLUMN IF NOT EXISTS gender TEXT NOT NULL DEFAULT 'unspecified'
        CHECK (gender IN ('unspecified', 'male', 'female', 'other')),
    ADD COLUMN IF NOT EXISTS last_seen_at TIMESTAMPTZ;

ALTER TABLE threads
    ADD COLUMN IF NOT EXISTS summary TEXT;

ALTER TABLE chat_memories
    ADD COLUMN IF NOT EXISTS visibility TEXT NOT NULL DEFAULT 'chat_only'
        CHECK (visibility IN ('shareable', 'chat_only', 'secret'));

CREATE INDEX IF NOT EXISTS idx_chat_memories_shareable
    ON chat_memories (chat_id, created_at DESC)
    WHERE visibility = 'shareable';

ALTER TABLE twin_settings
    ADD COLUMN IF NOT EXISTS ghost_text_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS auto_reply_when_offline BOOLEAN NOT NULL DEFAULT FALSE;

CREATE TABLE IF NOT EXISTS user_personas (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    style_rules TEXT NOT NULL DEFAULT '',
    public_facts JSONB NOT NULL DEFAULT '[]'::jsonb,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS relationship_contexts (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    peer_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_label TEXT NOT NULL DEFAULT '',
    formality TEXT NOT NULL DEFAULT 'casual',
    tone_notes TEXT NOT NULL DEFAULT '',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, peer_id)
);

CREATE TABLE IF NOT EXISTS twin_feedback (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    chat_id UUID NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    suggested_text TEXT NOT NULL,
    actual_text TEXT,
    outcome TEXT NOT NULL CHECK (outcome IN ('accepted', 'edited', 'dismissed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_twin_feedback_user_created
    ON twin_feedback (user_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_twin_feedback_user_outcome_created
    ON twin_feedback (user_id, outcome, created_at DESC);
