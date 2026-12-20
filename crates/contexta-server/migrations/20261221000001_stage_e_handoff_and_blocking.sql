-- Stage E: persist TwinNeedsOwner handoff state for offline owners + dedicated blocked_users table.

ALTER TABLE chat_members
    ADD COLUMN IF NOT EXISTS needs_owner_message_id UUID,
    ADD COLUMN IF NOT EXISTS needs_owner_reason TEXT,
    ADD COLUMN IF NOT EXISTS needs_owner_at TIMESTAMPTZ;

CREATE TABLE IF NOT EXISTS blocked_users (
    blocker_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    blocked_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (blocker_id, blocked_id)
);

CREATE INDEX IF NOT EXISTS idx_blocked_users_blocked_id
    ON blocked_users (blocked_id);

-- Backfill any existing blocked relationships from contacts.
INSERT INTO blocked_users (blocker_id, blocked_id)
SELECT owner_id, contact_user_id
FROM contacts
WHERE is_blocked = TRUE
ON CONFLICT (blocker_id, blocked_id) DO NOTHING;
