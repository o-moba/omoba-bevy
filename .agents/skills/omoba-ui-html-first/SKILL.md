---
name: omoba-ui-html-first
description: Find OMOBA screens, controls and navigation paths, prototype player UI changes in the clickable HTML mirror first, then port the reviewed layout and interactions to Bevy. Use for menus, pickers, HUD, overlays, visual polish and screen navigation.
---

# OMOBA interface development

## Find the screen and the path

Open [the mirror](../../../prototypes/ui-mirror/index.html) locally. **Screens** lists every registered state. **Flow map** shows tested journeys and can replay an intermediate step. For a location question, return the route, the path to it and the owning Rust code. No edits are needed.

Run from the repository root. Use a fragment for an exact match, or search by name, source path or native node.

```sh
python3 prototypes/ui-mirror/sync.py --find '#scoreboard'
python3 prototypes/ui-mirror/sync.py --find PracticeRoster
```

Read the matching renderer, the linked Rust module and the relevant [worklist](../../../prototypes/ui-mirror/TODO.md) item. Identify where the player came from, what commits the choice, what Back cancels and which state survives a return. Include the same overlay opened from different contexts when behavior differs.

## Make the HTML clickable first

1. Edit the example before changing Bevy. Keep its stable `#id`. Reuse the layout and actions in `concept.js`, `panels.js` or `match.js` and their styles. Preserve the viewer’s separation from the game frame.
2. Wire the entry, primary action and return using real `data-do` buttons. Update [flows.json](../../../prototypes/ui-mirror/flows.json) when a path changes. For a new state follow [the inventory rules](../../../prototypes/ui-mirror/README.md#coverage-and-checks). Map new native controls in `CONTROLS`. Edit the source data and regenerate the browser files with `python3 prototypes/ui-mirror/sync.py --write`.
3. Click through the change in English at the affected viewport. Check hierarchy, typography, spacing and focus. Measure available space after insets. Look for clipped labels, stranded grid space, hidden last rows and small touch targets. Exercise the relevant loading, empty, error and selected states. Fix issues in HTML first.
4. Run `python3 prototypes/ui-mirror/sync.py` and `python3 scripts/test_ui_mirror.py`. Use `node prototypes/ui-mirror/verify.cjs` with an available Playwright and Chromium installation to verify replay and geometry. Report the exact fragment and checks. For a design-only task, leave native implementation pending.

## Port and compare

For an implementation request, continue into Bevy after reviewing the example. Use **Locate Bevy controls** and the native source paths. Translate the layout constraints into the existing UI kit, responsive nodes and safe areas. Preserve localization, input routing, accessibility, server authority and real data. Keep demo timers, sample accounts and replay controls in HTML.

Compare the affected native state at the same viewport, language and data conditions. Use **Load Bevy capture** and **Overlay**. Check the action and return in the client as well as the still image. Keep private captures local. Record the build, viewport, evidence reference and any remaining differences in `PARITY` in [sync.py](../../../prototypes/ui-mirror/sync.py), regenerate and check the index. Close only the verified worklist items. If native verification is unavailable, state the gap and leave parity pending.
