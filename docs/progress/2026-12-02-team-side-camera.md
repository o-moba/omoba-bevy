# Player-relative battle camera

The 3D follow camera keeps the existing Green view and turns the Blue view
180 degrees around the vertical axis. Both teams face uphill from their
own Nexus with the same camera height, pitch, and zoom. From midfield, the
Dragon side appears below on Green and above on Blue. ARAM mirrors the
same team-relative view and preserves the rising bridge angle.

Both initial spawn paths use the shared camera offset and reset orbit
while keeping zoom. Minimap interactions still project into canonical
map coordinates, and screen-relative controls use the actual world camera.

The native Apple Silicon client captured both authoritative local practice
spawns in English at 1280×720. Each captured Nexus occupies the same
lower-left foreground and the midlane exit leads upper-right.

Focused tests passed for the camera, snapshot spawn, fallback spawn, stick
axes, and minimap projection. The geometry test verifies the Dragon pit's
screen half from the authored world anchor because it lies outside the
spawn captures.
