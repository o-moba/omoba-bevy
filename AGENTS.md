# Open Moba repository instructions

## Repository language

OMOBA is an international project. Write all repository content and public GitHub communication in English, even when the request or working conversation is in another language. This includes code comments, documentation, commit messages, issues, pull requests, reviews, changelogs, tags and release notes.

Before pushing or publishing, check the diff and preview the GitHub title, body and any generated text. Translate non-English prose. Preserve translations, localized legal text, language test fixtures and exact quotations in their original language. Write the surrounding explanation in English.

## Shared skills

Keep project guidance in this file, [shared skills](.agents/skills/) and [shared rules](.agents/rules/). Read the relevant files directly if your tool does not discover them. Keep personal configuration local.

- Before creating a branch or commit, pushing, opening a pull request or merging, follow the [OMOBA commit guide](.agents/skills/omoba-commit/SKILL.md). Use the current contributor's own Git identity. Never credit an assistant as author, committer or co-author. Stop before publishing if a tool would add an agent identity or promotional credit.
- For UI changes, follow the [verification budget](.agents/rules/ui-verification-budget.md) and [UI verification skill](.agents/skills/omoba-ui-verification/SKILL.md).
- For 2D character sprites, follow the [sprite workflow](.agents/skills/omoba-sprite-character/SKILL.md).

## Hero classes and abilities

For work on hero kits, combat behavior, role balance, or hero presentation, start with the [hero code map](docs/hero-code-map.md) and follow the [class navigator skill](.agents/skills/omoba-class-navigator/SKILL.md). The map links each class to its catalog data, combat handlers, and focused regression tests.

Update the affected row when you add or rename a class, change kit behavior, or move its implementation or tests.

## GitHub releases

Use the [release skill](.agents/skills/omoba-release/SKILL.md) for release preparation, tags, packages and publication. A successful build produces a draft. Verify the player guide, all four downloads, source record and checksums before publishing.

## Player interface

Use the [HTML-first UI skill](.agents/skills/omoba-ui-html-first/SKILL.md) for player interface work and to locate screens or controls. Start with **Screens** and **Flow map** in the [clickable mirror](prototypes/ui-mirror/README.md). Update and exercise the HTML route and its navigation before porting changes to Bevy. Keep the [worklist](prototypes/ui-mirror/TODO.md) current and verify the matching native state before recording parity. Keep private screenshots out of Git.
