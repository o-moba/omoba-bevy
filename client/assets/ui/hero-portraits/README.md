# Hero portraits

These 320 × 242 WebP portraits are rendered from the [OMOBA Set 01 models](../../avatars/manifest.json) by Wotori, VRM Public License 1.0, with bundled OMOBA expressions. [Project source](https://github.com/o-moba/omoba-bevy).

Use the stable hero ID as the filename. The Cleric portrait uses the set01-healer model. The client resolves these images for the bundled class defaults only. Keep the original catalogue thumbnails for other consumers. The expression on each roster tile is fixed and never reads a player's local photos or preferences.

For a new class, frame the default model from the shoulders up against a contrasting background. Keep the eyes and silhouette within the central square for round HUD crops. Check the roster at phone size and run the portrait coverage test in client/src/passport.rs.
