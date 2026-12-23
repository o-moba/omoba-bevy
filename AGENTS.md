# Open Moba repository instructions

## Hero classes and abilities

For work on hero kits, combat behavior, role balance, or hero presentation, start with the [hero code map](docs/hero-code-map.md) and follow the [class navigator skill](.agents/skills/omoba-class-navigator/SKILL.md). The map links each class to its catalog data, combat handlers, and focused regression tests.

Update the affected row when you add or rename a class, change kit behavior, or move its implementation or tests.

## Player interface

Start visual and interaction changes in the [HTML UI mirror](prototypes/ui-mirror/README.md). Update the affected route and [worklist](prototypes/ui-mirror/TODO.md) first, then bring the Bevy screen into line with the reviewed example. Preserve native behavior and safe areas. Compare the affected state at the same viewport and language and record remaining differences before closing its task.

Keep `scripts/ui_screen_map.json`, the design routes and native control names aligned. Run `python3 prototypes/ui-mirror/sync.py` and the [focused checks](prototypes/ui-mirror/README.md#coverage-and-checks). Never commit private captures or use a mock as proof of native parity.
