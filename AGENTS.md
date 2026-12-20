# Open Moba repository instructions

## Repository language

OMOBA is an international project. Write all repository content and public GitHub communication in English, even when the request or working conversation is in another language. This includes code comments, documentation, commit messages, issues, pull requests, reviews, changelogs, tags and release notes.

Before pushing or publishing, check the diff and preview the GitHub title, body and any generated text. Translate non-English prose. Preserve translations, localized legal text, language test fixtures and exact quotations in their original language. Write the surrounding explanation in English.

## Hero classes and abilities

For work on hero kits, combat behavior, role balance, or hero presentation, start with the [hero code map](docs/hero-code-map.md) and follow the [class navigator skill](.agents/skills/omoba-class-navigator/SKILL.md). The map links each class to its catalog data, combat handlers, and focused regression tests.

Update the affected row when you add or rename a class, change kit behavior, or move its implementation or tests.

## GitHub releases

Use the [release skill](.agents/skills/omoba-release/SKILL.md) for release preparation, tags, packages and publication. A successful build produces a draft. Verify the player guide, all four downloads, source record and checksums before publishing.
