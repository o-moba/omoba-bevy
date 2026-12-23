# Open Moba repository instructions

## Hero classes and abilities

For work on hero kits, combat behavior, role balance, or hero presentation, start with the [hero code map](docs/hero-code-map.md) and follow the [class navigator skill](.agents/skills/omoba-class-navigator/SKILL.md). The map links each class to its catalog data, combat handlers, and focused regression tests.

Update the affected row when you add or rename a class, change kit behavior, or move its implementation or tests.

## Player interface

Use the [HTML-first UI skill](.agents/skills/omoba-ui-html-first/SKILL.md) for player interface work and to locate screens or controls. Start with **Screens** and **Flow map** in the [clickable mirror](prototypes/ui-mirror/README.md). Update and exercise the HTML route and its navigation before porting changes to Bevy. Keep the [worklist](prototypes/ui-mirror/TODO.md) current and verify the matching native state before recording parity. Keep private screenshots out of Git.
