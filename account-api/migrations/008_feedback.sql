-- Reserved LR-20 migration. No account, session, raw address or device identifiers.
CREATE TABLE portal.feedback (
    request_hash text PRIMARY KEY,
    payload_hash text NOT NULL,
    submitted_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    region text NOT NULL CHECK (region IN ('ru','global')),
    channel text NOT NULL DEFAULT 'web' CHECK (channel = 'web'),
    category text NOT NULL CHECK (category IN ('bug','idea','balance','other')),
    platform text NOT NULL CHECK (platform IN ('web','android','ios','windows','macos','linux','other')),
    locale text NOT NULL CHECK (locale IN ('en','ru','zh')),
    message text NOT NULL CHECK (char_length(message) BETWEEN 1 AND 2000)
);
CREATE INDEX feedback_recent ON portal.feedback(submitted_at);
CREATE TABLE portal.feedback_limits (
    bucket bigint NOT NULL,
    identity_hash text NOT NULL,
    hits int NOT NULL,
    PRIMARY KEY(bucket, identity_hash)
);
REVOKE ALL ON portal.feedback, portal.feedback_limits FROM PUBLIC;
INSERT INTO portal.schema_version VALUES(8);
