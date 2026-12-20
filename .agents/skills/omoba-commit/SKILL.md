---
name: omoba-commit
description: Prepare OMOBA branches, commits, pull requests and merges. Use before committing, pushing or publishing to check contributor identities, English Conventional Commits and the outgoing changes.
---

# OMOBA commits and pull requests

## Scope and wording

Review `git status --short --branch`, `git diff` and `git diff --cached`. Stage only the intended changes. Keep independent fixes separate. Commit, push and merge only within the contributor's request.

Use neutral branch names such as `fix/mobile-nameplates` or `feature/hero-picker`. Write commit subjects and pull request titles in English using `type(scope): imperative summary`. Choose the scope from the affected game system or crate. Link an existing issue in the body when relevant. No ticket prefix is required.

```text
fix(client): distinguish enemy health bars on mobile
feat(lobby): preview hero skins before a match
test(account-api): cover regional sign-in
docs(contributing): explain commit attribution
```

Use the body to explain the reason for a change and any migration or compatibility impact. Follow [the repository language policy](../../../AGENTS.md) and [contribution checks](../../../CONTRIBUTING.md). In the pull request, describe the result, checks run and known limitations.

## Before creating a commit

Disable automatic assistant credits. Run these checks from the repository root in the actual worktree, including any environment overrides. The script uses Python 3.9 or later and the standard library.

```sh
git var GIT_AUTHOR_IDENT
git var GIT_COMMITTER_IDENT
python3 .agents/skills/omoba-commit/scripts/check_identity.py
```

For new work, both identities must belong to the current contributor. If either is missing, belongs to an assistant, or is a placeholder, stop and ask the contributor to configure their own identity. Never copy the maintainer's identity, guess an email, or silently change Git settings. Preserve the original human author when applying someone else's commit.

## Before publishing

Review every outgoing commit against the actual destination. For a pull request into `main`, run the following from the proposed branch. Use a trusted copy of the checker when reviewing outside contributions.

```sh
git fetch origin main
git diff --check origin/main...HEAD
python3 .agents/skills/omoba-commit/scripts/check_identity.py origin/main..HEAD
git log --format=fuller origin/main..HEAD
git diff origin/main...HEAD
```

- Stop on any failed check. The script flags known assistant identities. Manually inspect both identity fields and every full message, including trailers added by hooks or tools. Keep genuine human co-authors, sign-offs and license notices. Never add AI authors, committers, co-authors, signatures, badges or generated-by notices.
- If an old branch brings back previously removed history, start from the current target and port only the intended changes. Review the resulting range again. Never force-push or rewrite published commits without explicit approval.
- Preview the branch name, pull request title and body, and final merge or squash message. Repeat the checks on the latest pull request head before merging. Remove assistant branding from generated text, including release notes. If the tool forces attribution, use a neutral workflow or stop before publication.
