ALTER TABLE portal.social_identities
    DROP CONSTRAINT social_identities_provider_check,
    DROP CONSTRAINT social_identities_method_check,
    ADD CONSTRAINT social_identities_provider_method_check CHECK (
        (provider = 'vk' AND method IN ('vkid', 'ok_ru', 'mail_ru'))
        OR (provider = 'google' AND method = 'google')
        OR (provider = 'email' AND method = 'email')
    );

CREATE TABLE portal.email_sign_in (
    challenge_hash text PRIMARY KEY CHECK (challenge_hash ~ '^[0-9a-f]{64}$'),
    subject_hash text NOT NULL CHECK (subject_hash ~ '^[0-9a-f]{64}$'),
    code_hash text NOT NULL CHECK (code_hash ~ '^[0-9a-f]{64}$'),
    expires_at bigint NOT NULL,
    attempts smallint NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 5)
);
CREATE INDEX email_sign_in_expiry ON portal.email_sign_in(expires_at);

CREATE OR REPLACE FUNCTION portal.register_social_profile(identity_provider text, identity_subject text)
RETURNS text LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public, portal, pg_temp AS $$
DECLARE
    linked_profile text;
BEGIN
    IF identity_provider IS NULL OR identity_provider NOT IN ('vk', 'google', 'email')
       OR identity_subject IS NULL OR identity_subject !~ '^[0-9a-f]{64}$' THEN
        RAISE EXCEPTION 'invalid social identity' USING ERRCODE = '22023';
    END IF;
    SELECT profile_id INTO linked_profile FROM portal.social_identities
        WHERE provider = identity_provider AND subject_hash = identity_subject FOR UPDATE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'verified social identity required' USING ERRCODE = '22023';
    END IF;
    IF linked_profile IS NOT NULL THEN
        RETURN linked_profile;
    END IF;
    linked_profile := replace(gen_random_uuid()::text, '-', '')
                   || replace(gen_random_uuid()::text, '-', '');
    INSERT INTO public.career_profiles(profile_id, nickname) VALUES(linked_profile, 'Player');
    UPDATE portal.social_identities
        SET profile_id = linked_profile, linked_at = floor(extract(epoch FROM clock_timestamp()))::bigint
        WHERE provider = identity_provider AND subject_hash = identity_subject;
    RETURN linked_profile;
END $$;

INSERT INTO portal.schema_version VALUES(12);
