-- Regional operator queues. The runtime may enqueue a request but never close it.
CREATE TABLE portal.deletion_requests (
    profile_id text PRIMARY KEY REFERENCES public.career_profiles(profile_id) ON DELETE CASCADE,
    requested_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE portal.chat_reports (
    reporter text NOT NULL REFERENCES public.career_profiles(profile_id) ON DELETE CASCADE,
    server_epoch text NOT NULL,
    match_id text NOT NULL,
    event_id text NOT NULL,
    evidence jsonb NOT NULL CHECK (octet_length(evidence::text) <= 4096),
    submitted_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    reviewed_at timestamptz,
    PRIMARY KEY (reporter,server_epoch,match_id,event_id)
);
CREATE INDEX chat_review_queue ON portal.chat_reports(submitted_at) WHERE reviewed_at IS NULL;
REVOKE ALL ON portal.deletion_requests, portal.chat_reports FROM PUBLIC;
INSERT INTO portal.schema_version VALUES(16);
