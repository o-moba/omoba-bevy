ALTER TABLE portal.email_sign_in
    ADD COLUMN password_registration boolean NOT NULL DEFAULT false;

CREATE TABLE portal.email_passwords (
    subject_hash text PRIMARY KEY,
    provider text NOT NULL DEFAULT 'email' CHECK (provider = 'email'),
    salt text NOT NULL CHECK (salt ~ '^[0-9a-f]{32}$'),
    verifier text NOT NULL CHECK (verifier ~ '^[0-9a-f]{64}$'),
    FOREIGN KEY (provider, subject_hash)
        REFERENCES portal.social_identities(provider, subject_hash) ON DELETE CASCADE
);

INSERT INTO portal.schema_version VALUES(13);
