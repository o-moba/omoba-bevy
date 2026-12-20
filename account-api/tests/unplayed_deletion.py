"""Exercise the operator workflow on disposable PostgreSQL only. No game build."""
from pathlib import Path
import secrets
import subprocess
import time


ROOT = Path(__file__).resolve().parents[2]
OPERATION = (ROOT / "account-api/ops/complete_unplayed_deletion.sql").read_text()
RECEIPT = (ROOT / "account-api/src/deletion_receipt.sql").read_text()
STAMP = "2026-12-01 10:00:00+00"
SUBJECT = "a" * 64


def sql(container, statement, *args, refused=None):
    run = subprocess.run(
        ["docker", "exec", "-i", container, "psql", "-XqAt", "-U", "postgres",
         "-v", "ON_ERROR_STOP=1", *args], text=True, input=statement,
        capture_output=True, timeout=30,
    )
    if refused:
        assert run.returncode and refused in run.stderr, (run.stdout, run.stderr)
    else:
        assert run.returncode == 0, run.stderr
    return run.stdout.strip()


def prepare(container, region):
    provider = "vk" if region == "ru" else "google"
    method = "vkid" if region == "ru" else "google"
    batches = [
        "BEGIN; CREATE TABLE career_schema_version(version INTEGER PRIMARY KEY);",
        "INSERT INTO career_schema_version VALUES(1);",
    ]
    for folder in ("career-store/migrations/postgres", "account-api/migrations"):
        batches.extend(p.read_text() for p in sorted((ROOT / folder).glob("*.sql")))
    sql(container, "\n".join(batches) + """
INSERT INTO career_account_region(region) VALUES(:'test_region');
INSERT INTO career_profiles(profile_id,nickname)
    VALUES(repeat('a',64),'Case#5678'),(repeat('b',64),'Friend#1234');
INSERT INTO career_keys(public_key,profile_id,label,revoked_at)
    VALUES(repeat('1',64),repeat('a',64),'Phone',NULL),
          (repeat('2',64),repeat('a',64),'Old device','2025-01-01'),
          (repeat('3',64),repeat('b',64),'Friend device',NULL);
INSERT INTO portal.deletion_requests VALUES(repeat('a',64),'2026-12-01 10:00:00+00');
INSERT INTO portal.web_sessions(session_id,profile_id,token_hash,created_at,last_seen,expires_at)
    VALUES('session',repeat('a',64),'token',1,2,3);
INSERT INTO portal.operation_receipts VALUES('session','op','hash','{}',3);
INSERT INTO portal.recovery_codes(code_hash,profile_id,created_at) VALUES('code',repeat('a',64),1);
INSERT INTO career_friendships(low_id, high_id, requested_by)
    VALUES(repeat('a',64),repeat('b',64),repeat('b',64));
INSERT INTO portal.profile_settings(profile_id) SELECT profile_id FROM career_profiles;
INSERT INTO portal.social_identities(provider,subject_hash,method,profile_id,created_at,last_login_at,linked_at)
    VALUES('email',repeat('e',64),'email',repeat('a',64),1,2,2),
          (:'provider',repeat('f',64),:'method',repeat('a',64),1,2,2);
INSERT INTO portal.registration_terms(provider,subject_hash,terms_version,channel)
    VALUES('email',repeat('e',64),'2','game');
INSERT INTO portal.email_passwords(subject_hash,salt,verifier)
    VALUES(repeat('e',64),repeat('f',32),repeat('d',64));
INSERT INTO portal.email_sign_in(challenge_hash,subject_hash,code_hash,expires_at)
    VALUES(repeat('9',64),repeat('e',64),repeat('8',64),3);
INSERT INTO portal.face_submissions(id,profile_id,sha256,document,permission)
    VALUES(repeat('a',64),repeat('a',64),repeat('b',64),'{}','omoba-v1');
COMMIT;
""", "-v", "test_region=" + region, "-v", "provider=" + provider, "-v", "method=" + method)


    sql(container, "CREATE ROLE test_portal; CREATE ROLE test_game;")
    sql(container, (ROOT / "account-api/ops/grants.sql").read_text(),
        "-v", "portal_role=test_portal", "-v", "game_role=test_game")


def verify(container, market):
    def run(region=market, profile=SUBJECT, stamp=STAMP, apply=True, refused=None):
        args = ["-v", "region=" + region, "-v", "profile_id=" + profile, "-v", "requested_at=" + stamp]
        if apply:
            args.extend(["-v", "apply_deletion=on"])
        return sql(container, OPERATION, *args, refused=refused)

    assert sql(container, """SELECT has_table_privilege('test_portal',
        'portal.deletion_requests','DELETE')""") == "f"
    assert "rolled back" in run(apply=False)
    run(region="ru" if market == "global" else "global", refused="Unexpected account region")
    run(profile="b" * 64, refused="Missing or stale")
    run(stamp="2026-12-02", refused="Missing or stale")
    for insert, cleanup, reason in [
        ("INSERT INTO portal.chat_reports(reporter,server_epoch,match_id,event_id,evidence) "
         "VALUES(repeat('b',64),'1','2','3',jsonb_build_object('sender',repeat('a',64)))",
         "DELETE FROM portal.chat_reports", "Safety or fair-play"),
        ("INSERT INTO portal.supporter_accounts VALUES(repeat('a',64),gen_random_uuid()::text)",
         "DELETE FROM portal.supporter_accounts", "Review payments"),
        ("UPDATE portal.face_submissions SET status='approved'",
         "UPDATE portal.face_submissions SET status='pending'", "Review payments"),
        ("UPDATE career_profiles SET matches_played=1",
         "UPDATE career_profiles SET matches_played=0", "Expected one unplayed"),
        ("INSERT INTO career_presence VALUES(repeat('a',64),'fixture',NULL,now()+interval '1 hour')",
         "DELETE FROM career_presence", "current activity"),
    ]:
        sql(container, insert)
        run(refused=reason)
        sql(container, cleanup)
    assert sql(container, "SELECT nickname FROM career_profiles WHERE profile_id=repeat('a',64)") == "Case#5678"
    assert sql(container, "SELECT count(*) FROM career_keys WHERE revoked_at IS NULL") == "2"
    assert sql(container, "SELECT count(*) FROM portal.web_sessions") == "1"
    assert "Committed one" in run()
    run(refused="Missing or stale")
    for table in ("portal.operation_receipts", "portal.web_sessions", "portal.recovery_codes",
                  "portal.deletion_requests", "portal.social_identities", "portal.registration_terms",
                  "portal.email_passwords", "portal.email_sign_in", "career_friendships", "portal.face_submissions"):
        assert sql(container, f"SELECT count(*) FROM {table}") == "0", table
    assert sql(container, "SELECT nickname FROM career_profiles WHERE profile_id=repeat('a',64)") == "Deleted#0000"
    assert sql(container, "SELECT nickname FROM career_profiles JOIN portal.profile_settings USING(profile_id)") == "Friend#1234"
    assert sql(container, "SELECT public_key FROM career_keys WHERE revoked_at IS NULL") == "3" * 64
    # Use the production query. Only the device active at erasure qualifies.
    def receipts():
        query = "SET ROLE test_portal; PREPARE receipt(text) AS " + RECEIPT + ";"
        for key in "1234":
            query += f"EXECUTE receipt(repeat('{key}',64));"
        return sql(container, query).splitlines()

    assert receipts() == ["t", "f", "f", "f"]
    sql(container, """
        BEGIN;
        UPDATE career_keys SET revoked_at=now()-interval '31 days' WHERE public_key=repeat('1',64);
        UPDATE portal.audit_events SET created_at=now()-interval '31 days' WHERE event='deletion_completed';
        COMMIT;
    """)
    assert receipts() == ["f"] * 4
    print("PASS: rollback, request binding, review holds, revocation, cleanup, isolation, receipt and expiry")


def exercise(region):
    # No published port, host mount, host credentials or remote database URL.
    name = "omoba-delete-" + secrets.token_hex(8)
    subprocess.run(["docker", "run", "--rm", "--network=none", "--pull=never", "-d",
                    "--name", name, "--tmpfs", "/var/lib/postgresql/data",
                    "-e", "POSTGRES_HOST_AUTH_METHOD=trust", "postgres:16-alpine"],
                   check=True, stdout=subprocess.DEVNULL)
    try:
        for _ in range(60):
            if subprocess.run(["docker", "exec", name, "pg_isready", "-U", "postgres", "-h", "127.0.0.1"],
                              stdout=subprocess.DEVNULL).returncode == 0:
                break
            time.sleep(0.5)
        else:
            raise RuntimeError("Disposable PostgreSQL unavailable")
        prepare(name, region)
        verify(name, region)
    finally:
        subprocess.run(["docker", "stop", name], check=True, stdout=subprocess.DEVNULL)


if __name__ == "__main__":
    for region in ("ru", "global"):
        print(region, flush=True)
        exercise(region)
