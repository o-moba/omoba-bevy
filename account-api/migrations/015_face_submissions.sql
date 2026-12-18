-- Only the reviewer role may change status. Preserve the exact SDK bytes.
CREATE TABLE portal.face_submissions (
    id text PRIMARY KEY CHECK (id ~ '^[0-9a-f]{64}$'),
    profile_id text NOT NULL REFERENCES public.career_profiles(profile_id) ON DELETE CASCADE,
    sha256 text NOT NULL CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    document text NOT NULL CHECK (octet_length(document) BETWEEN 1 AND 16384),
    permission text NOT NULL CHECK (permission = 'omoba-v1'),
    status text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','rejected')),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    reviewed_at timestamptz,
    UNIQUE(profile_id,sha256)
);
CREATE INDEX face_review_queue ON portal.face_submissions(status,created_at);
REVOKE ALL ON portal.face_submissions FROM PUBLIC;
INSERT INTO portal.schema_version VALUES(15);
