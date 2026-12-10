# Ranked entry

Rated workers alternate one seat from each team, beginning with Green.
A pick has a 20-second window and global hero reservation on confirmation.
The worker confirms the available choice at expiry or chooses a free canonical
hero. The final 15-second window keeps heroes locked and admits only valid
cosmetics and equipment before asset loading.

The 2D draft shows the local team on the left and the opponents on the right
for either faction. The final screen uses the team stage with the local
character at center. The stage metadata travels alongside the existing Draft
phase, and legacy snapshots omit it. Open the new Ranked flow with a client
and worker that support this metadata.

The initial allocation deadline stays at 60 seconds. A complete Ranked roster
has a further bounded budget for all pick timers, the loadout, asset loading,
and durable start. The receipt, allocation, admission, and timeout evidence
stays local to this development run.

## Verification

- Checked the pick screen and final 3D lineup in English at 1280×720 with
  the native Mac offscreen renderer. The fixture verified all 17 hero names,
  both columns, the active picker, five loaded allied models, the centered
  player, and the canonical skin label.
- Ten signed clients joined one Rated worker with scratch PostgreSQL.
  Three turns expired at about 20 seconds each. The initial join deadline
  passed while the same worker progressed through the draft. All ten heroes
  were distinct, the accepted weapon survived the 15-second window, and all
  clients reached Running. The same run covered Casual handoff.
- Focused server tests exercised a mock approved hosted skin, timeouts,
  reconnects, and previously accepted choices. Client tests covered draft
  actions, loading, the Offline Practice picker, and locale keys.
