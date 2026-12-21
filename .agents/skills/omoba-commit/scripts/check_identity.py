"""Check effective Git identities or every commit in a revision range."""

import argparse
import re
import subprocess
import sys


AGENT = re.compile(
    r"(?:openai-)?codex(?:-cli)?|chatgpt(?:-codex-connector)?|"
    r"claude(?:-code(?:-action)?|-(?:opus|sonnet|haiku|fable)[-.\d]*)?|"
    r"(?:github-)?copilot(?:-(?:swe-)?agent)?|cursor(?:-?agent)?|"
    r"(?:google-)?gemini(?:-cli|-code-assist)?|google-labs-jules|"
    r"devin-ai(?:-integration)?|amazon-q-developer|aider|windsurf|"
    r"cline|roo-code|kimi-cli|sweep-ai",
    re.I,
)
TRAILER = re.compile(r"^[ \t]*co-authored-by[ \t]*:[ \t]*(.*)$", re.I | re.M)


def git(*args):
    return subprocess.check_output(["git", *args], text=True, errors="replace")


def is_agent(identity):
    name, _, address = identity.partition("<")
    name = re.sub(r"\s+", "-", name.strip().lower()).removesuffix("[bot]")
    email = address.partition(">")[0].strip().lower()
    login, _, domain = email.partition("@")
    login = re.sub(r"^\d+\+", "", login).removesuffix("[bot]")
    if AGENT.fullmatch(name) or AGENT.fullmatch(login):
        return True
    if domain in {"localhost", "localhost.localdomain"} and login in {"kimi", "devin"}:
        return True
    return login in {"noreply", "no-reply", "agent", "devin"} and domain in {
        "openai.com", "anthropic.com", "cursor.com", "cursor.sh", "devin.ai", "cognition.ai"
    }


def findings(revision):
    if revision is None:
        for role in ("AUTHOR", "COMMITTER"):
            if is_agent(git("var", f"GIT_{role}_IDENT")):
                yield "worktree", role.lower()
        return

    # Raw names and addresses ignore mailmap aliases. NULs preserve multiline messages.
    output = git(
        "log", "-z", "--format=%H%x00%an <%ae>%x00%cn <%ce>%x00%B",
        "--end-of-options", revision, "--",
    )
    fields = output.split("\0")
    if fields.pop() or len(fields) % 4:
        raise ValueError("Unexpected Git log format")
    for index in range(0, len(fields), 4):
        sha, author, committer, body = fields[index:index + 4]
        if is_agent(author):
            yield sha[:12], "author"
        if is_agent(committer):
            yield sha[:12], "committer"
        if any(is_agent(line) for line in TRAILER.findall(body)):
            yield sha[:12], "co-author"
        subject = body.partition("\n")[0]
        if subject.startswith("Merge ") and re.search(r"\b(?:codex|claude|copilot)/", subject, re.I):
            yield sha[:12], "branch prefix in merge message"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision", nargs="?", help="e.g. origin/main..HEAD")
    args = parser.parse_args()
    failed = False
    for source, role in findings(args.revision):
        print(f"{source}: review possible assistant {role}", file=sys.stderr)
        failed = True
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
