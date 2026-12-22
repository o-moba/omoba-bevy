-- Read on the selected regional host. One escaped JSON object per report.
-- Optional psql variables: category (bug/idea/balance/other), before (ISO timestamp).
\set ON_ERROR_STOP on
\pset tuples_only on
\pset format unaligned
\pset pager off
\if :{?category}
\else
\set category ''
\endif
\if :{?before}
\else
\set before 'infinity'
\endif
BEGIN READ ONLY;
SET LOCAL TIME ZONE 'UTC';
SELECT row_to_json(report) FROM (
    SELECT submitted_at, region, channel, category, platform, locale, message
    FROM portal.feedback
    WHERE (:'category' = '' OR category = :'category')
      AND submitted_at < :'before'::timestamptz
      AND submitted_at >= now() - interval '90 days'
    ORDER BY submitted_at DESC
    LIMIT 50
) report;
COMMIT;
