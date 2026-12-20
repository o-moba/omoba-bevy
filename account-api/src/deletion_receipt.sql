-- Only a key revoked at the exact time of completed erasure may read a receipt.
SELECT EXISTS (
    SELECT FROM public.career_keys k JOIN portal.audit_events a
        ON a.profile_id=k.profile_id AND a.created_at=k.revoked_at
    WHERE k.public_key=$1 AND a.event='deletion_completed'
        AND a.created_at > clock_timestamp() - interval '30 days'
)
