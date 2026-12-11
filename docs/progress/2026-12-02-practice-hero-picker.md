# Offline Practice hero picker

The native 3D practice lobby now starts with a role-filtered roster of named
hero portraits. A separate live model stage shows the selected hero and the
name of the playable skin. The selected hero remains in the preview when the
roster filter changes. Start practice uses that hero and skin.

Desktop arrows and horizontal touch swipes share the skin carousel action.
The shipped practice catalog contains one admitted skin per hero. The skin
name is visible and both carousel buttons are inactive for that case.
Practice skin choice is scoped to this visit to the picker.

Compact landscape places Start practice in the header to give the model more
space. The roster scrolls independently. The scope is native 3D Offline
Practice. The ARAM, 2D, and online screens keep their existing flows.

## Verification

- Built for Apple Silicon and verified the ad hoc signature of the local Mac app.
- Opened Offline Practice in the English 1280×720 Mac client, verified all 17
  hero cards, filtered to ADC, selected Ranger, and returned the roster to All.
  The live preview displayed Olive Ranger. The in-process host admitted
  Ranger with the same skin from Start practice.
- The final source and signed app repeated that functional sequence. The visible
  screenshot predates a refactor of the stable automation ID that preserves the
  exact ID and UI. Repeated screenshot attempts returned black window readbacks.
- Client tests cover role filtering, compact landscape layout, synthetic
  horizontal touch gestures, desktop arrow keys, and skin selection. No
  physical iPhone run was performed.
