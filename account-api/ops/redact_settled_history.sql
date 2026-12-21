-- Internal step of complete_deletion.sql only. No standalone or online mode.
-- The caller holds ACCESS EXCLUSIVE locks from before its first snapshot.
DO $$
DECLARE
    target text;
    match_count bigint;
BEGIN
    SELECT subject INTO STRICT target FROM pg_temp.deletion_case WHERE history;
    IF NOT EXISTS (SELECT FROM pg_locks WHERE pid=pg_backend_pid()
        AND relation='public.career_matches'::regclass AND mode='AccessExclusiveLock' AND granted)
       OR NOT EXISTS (SELECT FROM portal.audit_events WHERE event='deletion_completed'
                      AND profile_id=target AND created_at>=transaction_timestamp())
       OR EXISTS (SELECT FROM public.career_keys WHERE profile_id=target AND revoked_at IS NULL) THEN
        RAISE EXCEPTION 'Missing locked erasure transaction';
    END IF;
    IF NOT EXISTS (SELECT FROM pg_trigger WHERE tgrelid='public.career_matches'::regclass
            AND tgname='career_match_guard' AND tgenabled='O' AND tgtype=27
            AND tgfoid='public.career_guard_match()'::regprocedure
            AND tgqual IS NULL AND tgnargs=0 AND tgattr=''::int2vector)
       OR EXISTS (SELECT FROM pg_trigger WHERE tgrelid='public.career_matches'::regclass
                  AND NOT tgisinternal AND tgname<>'career_match_guard') THEN
        RAISE EXCEPTION 'Unexpected match guard definition';
    END IF;
    SELECT count(*) INTO match_count FROM public.career_participants WHERE profile_id=target;
    IF match_count=0 OR EXISTS (
        SELECT FROM public.career_participants cp JOIN public.career_matches m USING(result_id)
        WHERE cp.profile_id=target AND (m.status<>'settled' OR
            (SELECT count(*) FROM jsonb_array_elements(m.result->'participants') AS slot(item)
             WHERE slot.item->>'profile_id'=target AND slot.item->>'player_id'=cp.player_id)<>1)
    ) THEN
        RAISE EXCEPTION 'Missing or unsettled participant history';
    END IF;
END $$;

-- Keep the seat, game character, outcome and numeric inputs intact. Remove the
-- public account reference and personal cosmetics from each historical copy.
CREATE FUNCTION pg_temp.redacted_roster(payload jsonb, subject text, player text)
RETURNS jsonb LANGUAGE plpgsql AS $$
DECLARE
    pos integer;
    seat jsonb;
    output jsonb := payload;
    found_seat boolean := false;
BEGIN
    IF jsonb_typeof(payload->'participants') IS DISTINCT FROM 'array' THEN
        RAISE EXCEPTION 'Invalid participant list';
    END IF;
    FOR pos IN 0..jsonb_array_length(payload->'participants')-1 LOOP
        seat := payload->'participants'->pos;
        IF seat->>'profile_id'=subject THEN
            IF found_seat OR seat->>'player_id' IS DISTINCT FROM player
               OR coalesce((seat->>'is_bot')::boolean,false) THEN
                RAISE EXCEPTION 'Ambiguous participant identity';
            END IF;
            found_seat := true;
            output := jsonb_set(output, ARRAY['participants',pos::text], seat ||
                '{"nickname":"Deleted player","profile_id":null,"avatar":null,"sprite_character":null}'::jsonb);
        ELSIF seat->>'player_id'=player THEN
            RAISE EXCEPTION 'Inconsistent participant identity';
        END IF;
    END LOOP;
    -- An unrated player may have joined after the initial allocation.
    RETURN output;
END $$;

-- A transaction-local replacement policy accepts exactly the deterministic
-- redaction of a single settled participant. It rejects every other write.
CREATE FUNCTION pg_temp.guard_redaction() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    target text;
    player text;
    expected public.career_matches%ROWTYPE;
BEGIN
    IF TG_OP<>'UPDATE' OR OLD.status<>'settled' THEN
        RAISE EXCEPTION 'Only settled history may be redacted';
    END IF;
    SELECT subject INTO STRICT target FROM pg_temp.deletion_case WHERE history;
    SELECT player_id INTO STRICT player FROM public.career_participants
        WHERE result_id=OLD.result_id AND profile_id=target;
    expected := OLD;
    expected.allocation := pg_temp.redacted_roster(OLD.allocation,target,player);
    expected.checkpoint := pg_temp.redacted_roster(OLD.checkpoint,target,player);
    expected.intent := pg_temp.redacted_roster(OLD.intent,target,player);
    expected.result := pg_temp.redacted_roster(OLD.result,target,player);
    IF NEW IS DISTINCT FROM expected THEN
        RAISE EXCEPTION 'Change outside verified participant redaction';
    END IF;
    RETURN NEW;
END $$;

CREATE OR REPLACE TRIGGER career_match_guard BEFORE UPDATE OR DELETE ON public.career_matches
    FOR EACH ROW EXECUTE FUNCTION pg_temp.guard_redaction();
UPDATE public.career_matches m
    SET allocation=pg_temp.redacted_roster(m.allocation,c.subject,p.player_id),
        checkpoint=pg_temp.redacted_roster(m.checkpoint,c.subject,p.player_id),
        intent=pg_temp.redacted_roster(m.intent,c.subject,p.player_id),
        result=pg_temp.redacted_roster(m.result,c.subject,p.player_id)
    FROM pg_temp.deletion_case c JOIN public.career_participants p ON p.profile_id=c.subject
    WHERE m.result_id=p.result_id;
CREATE OR REPLACE TRIGGER career_match_guard BEFORE UPDATE OR DELETE ON public.career_matches
    FOR EACH ROW EXECUTE FUNCTION public.career_guard_match();

-- The normal projector regenerates source hashes from canonical Rust
-- serialization. It ignores anonymous seats and preserves other players' facts.
DELETE FROM portal.projected_results WHERE result_id IN (
    SELECT result_id FROM public.career_participants JOIN pg_temp.deletion_case ON profile_id=subject
);
DELETE FROM portal.player_match_facts WHERE profile_id=(SELECT subject FROM pg_temp.deletion_case);
DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_trigger WHERE tgrelid='public.career_matches'::regclass
                   AND tgname='career_match_guard' AND tgenabled='O' AND tgtype=27
                   AND tgfoid='public.career_guard_match()'::regprocedure)
    THEN
        RAISE EXCEPTION 'Unexpected restored guard';
    END IF;
    UPDATE pg_temp.deletion_case SET history_checked=true;
END $$;
