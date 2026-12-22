-- Operator use only, after draining regional writers and reviewing the request.
-- See DELETION.md. psql -X, one connection per case. Defaults to rollback.
\set ON_ERROR_STOP on
\if :{?apply_deletion}
\else
  \set apply_deletion false
\endif
\set redact_matches false
\if :{?include_history}
  \if :include_history
    \set redact_matches true
  \endif
\endif
BEGIN ISOLATION LEVEL SERIALIZABLE;
SET LOCAL search_path = pg_catalog, public, pg_temp;
SET LOCAL lock_timeout = '3s';
SET LOCAL statement_timeout = '15s';
\if :redact_matches
  -- No game, projector or other erasure may access the receipts during maintenance.
  LOCK TABLE public.career_matches, public.career_participants,
      portal.projected_results, portal.player_match_facts IN ACCESS EXCLUSIVE MODE NOWAIT;
\endif
CREATE TEMP TABLE deletion_case (
    region text, subject text, requested timestamptz, history boolean NOT NULL,
    history_checked boolean NOT NULL DEFAULT false
) ON COMMIT DROP;
INSERT INTO pg_temp.deletion_case(region, subject, requested, history) VALUES (:'region', :'profile_id', :'requested_at'::timestamptz, :'redact_matches'::boolean);

DO $$
DECLARE
    target text;
    expected_region text;
    expected_time timestamptz;
    completed_at timestamptz;
    redact boolean;
BEGIN
    SELECT subject, region, requested, history INTO STRICT target, expected_region, expected_time, redact
        FROM pg_temp.deletion_case;
    IF expected_region NOT IN ('global','ru') OR expected_region IS NULL OR
       (SELECT region FROM public.career_account_region WHERE singleton) IS DISTINCT FROM expected_region OR
       (SELECT array_agg(version ORDER BY version) FROM public.career_schema_version)
           IS DISTINCT FROM ARRAY[1,2,3,4,5,6,7,8,9,10,11,12,13,14] OR
       (SELECT array_agg(version ORDER BY version) FROM portal.schema_version)
           IS DISTINCT FROM ARRAY[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16] THEN
        RAISE EXCEPTION 'Unexpected account region or schema';
    END IF;
    PERFORM 1 FROM public.career_profiles WHERE profile_id=target
        AND (redact OR (matches_played=0 AND rated_matches=0 AND progression_xp=0
                        AND completed_public_matches=0)) FOR UPDATE;
    IF NOT FOUND THEN RAISE EXCEPTION 'Expected one unplayed profile'; END IF;
    PERFORM 1 FROM portal.deletion_requests
        WHERE profile_id=target AND requested_at=expected_time FOR UPDATE;
    IF NOT FOUND THEN RAISE EXCEPTION 'Missing or stale deletion request'; END IF;
    IF EXISTS (SELECT FROM public.career_active_profiles WHERE profile_id=target)
        OR (NOT redact AND EXISTS (SELECT FROM public.career_participants WHERE profile_id=target))
        OR EXISTS (SELECT FROM public.career_presence WHERE profile_id=target AND expires_at>clock_timestamp())
        OR EXISTS (SELECT FROM public.career_ready_members WHERE profile_id=target)
        OR EXISTS (SELECT FROM public.career_ranked_archives WHERE profile_id=target)
        OR (NOT redact AND EXISTS (SELECT FROM portal.player_match_facts WHERE profile_id=target)) THEN
        RAISE EXCEPTION 'Play history or current activity needs separate review';
    END IF;
    IF EXISTS (SELECT FROM portal.supporter_accounts WHERE profile_id=target)
        OR EXISTS (SELECT FROM portal.supporter_orders WHERE profile_id=target)
        OR EXISTS (SELECT FROM portal.supporter_events WHERE profile_id=target)
        OR EXISTS (SELECT FROM portal.supporter_grants WHERE profile_id=target)
        OR EXISTS (SELECT FROM portal.supporter_yookassa_attempts WHERE profile_id=target)
        OR EXISTS (SELECT FROM portal.ekza_library_links WHERE profile_id=target)
        OR EXISTS (SELECT FROM portal.face_submissions WHERE profile_id=target AND status='approved') THEN
        RAISE EXCEPTION 'Review payments, published submissions or external links first';
    END IF;
    IF EXISTS (SELECT FROM public.career_moderation_events WHERE profile_id=target)
        OR EXISTS (SELECT FROM public.career_sanctions WHERE profile_id=target)
        OR EXISTS (SELECT FROM public.career_abandon_events WHERE profile_id=target)
        OR EXISTS (SELECT FROM public.career_play_penalties WHERE profile_id=target)
        OR EXISTS (SELECT FROM public.career_queue_penalties WHERE profile_id=target)
        OR EXISTS (SELECT FROM public.career_queue_dodge_events WHERE profile_id=target)
        OR EXISTS (SELECT FROM portal.chat_reports WHERE reporter=target OR evidence->>'sender'=target) THEN
        RAISE EXCEPTION 'Safety or fair-play records need separate review';
    END IF;

    -- Keep revoked-key tombstones. A previous revocation cannot receive a
    -- completion receipt. The timestamp is shared only by this batch of keys.
    completed_at := clock_timestamp();
    UPDATE public.career_keys SET revoked_at=completed_at, label='Deleted'
        WHERE profile_id=target AND revoked_at IS NULL;
    IF NOT FOUND THEN RAISE EXCEPTION 'No active device to receive confirmation'; END IF;
    UPDATE public.career_keys SET label='Deleted' WHERE profile_id=target AND label<>'Deleted';

    DELETE FROM portal.operation_receipts WHERE session_id IN
        (SELECT session_id FROM portal.web_sessions WHERE profile_id=target);
    DELETE FROM portal.web_pairings WHERE profile_id=target;
    DELETE FROM portal.web_sessions WHERE profile_id=target;
    DELETE FROM portal.recovery_codes WHERE profile_id=target;
    DELETE FROM portal.device_enrollments WHERE profile_id=target
        OR (profile_id IS NULL AND public_key IN
            (SELECT public_key FROM public.career_keys WHERE profile_id=target));
    DELETE FROM portal.email_sign_in WHERE subject_hash IN
        (SELECT subject_hash FROM portal.social_identities WHERE provider='email' AND profile_id=target);
    -- Cascades remove login tickets, links, password records and acceptances.
    DELETE FROM portal.social_identities WHERE profile_id=target;
    DELETE FROM portal.profile_settings WHERE profile_id=target;
    DELETE FROM portal.supporter_preferences WHERE profile_id=target;
    DELETE FROM portal.class_builds WHERE profile_id=target;
    DELETE FROM portal.face_submissions WHERE profile_id=target;
    DELETE FROM public.career_friendships WHERE low_id=target OR high_id=target;
    DELETE FROM public.career_presence WHERE profile_id=target;
    DELETE FROM portal.audit_events WHERE profile_id=target;
    -- Use a new free tag instead of keeping the former player's public tag.
    UPDATE public.career_profiles SET rating=1000, matches_played=0, rated_matches=0,
        wins=0, losses=0, progression_xp=0, completed_public_matches=0, season_rated_matches=0,
        season_wins=0, season_losses=0, season_completed_matches=0, latest_ranked_badge=NULL,
        nickname=(
        SELECT 'Deleted#'||lpad(n::text,4,'0') FROM generate_series(0,9999) AS n
        WHERE NOT EXISTS (
            SELECT FROM public.career_profiles p
            WHERE lower(p.nickname COLLATE "und-x-icu")='deleted#'||lpad(n::text,4,'0')
        ) ORDER BY n LIMIT 1
    ) WHERE profile_id=target;
    DELETE FROM portal.deletion_requests WHERE profile_id=target;
    INSERT INTO portal.audit_events(profile_id,event,created_at)
        VALUES(target,'deletion_completed',completed_at);
END $$;
\if :redact_matches
  \ir redact_settled_history.sql
\endif
DO $$
BEGIN
    IF (SELECT history IS DISTINCT FROM history_checked FROM pg_temp.deletion_case)
        OR EXISTS (SELECT FROM public.career_matches m, pg_temp.deletion_case c
                   WHERE position(c.subject IN to_jsonb(m)::text)>0) THEN
        RAISE EXCEPTION 'History verification incomplete';
    END IF;
END $$;
\if :apply_deletion
  COMMIT;
  \echo Committed one account deletion.
\else
  ROLLBACK;
  \echo Dry run rolled back. No account deleted.
\endif
