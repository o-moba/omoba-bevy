-- Each region owns its own acceptance records. No addresses, IPs or device IDs.
CREATE TABLE portal.registration_terms (
    provider text NOT NULL,
    subject_hash text NOT NULL,
    terms_version text NOT NULL CHECK (terms_version ~ '^[0-9a-z][0-9a-z.-]{0,31}$'),
    channel text NOT NULL CHECK (channel IN ('game','portal')),
    accepted_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (provider, subject_hash, terms_version, channel),
    FOREIGN KEY (provider, subject_hash)
        REFERENCES portal.social_identities(provider, subject_hash) ON DELETE CASCADE
);
INSERT INTO portal.schema_version VALUES(14);
