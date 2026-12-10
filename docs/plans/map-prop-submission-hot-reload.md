# Map prop submissions and hot reload pilot

EazyHood's [Calyx Lantern contribution (#168)](https://github.com/o-moba/omoba-bevy/pull/168) inspired this pilot. It gives us a real map prop and an existing instance on Verdant Confluence to verify the workflow end to end.

Use the [existing Studio asset submission workflow](studio-skill-asset-catalog.md) as the starting point. The integration layer will publish approved model revisions, and the game will reference the approved asset and the map instance it belongs to. Published GLBs will live in the asset registry.

## Pilot checks

- [ ] Submit and approve Calyx Lantern through the integration layer with its credit, license and provenance.
- [ ] Load the approved revision on `environment.glb:lantern / 0001` in a local match using the integration reference.
- [ ] Publish a second revision and verify that the running client updates the same prop without a restart or a new GLB commit.
- [ ] Verify that a failed update keeps a working visual and that collision and gameplay match the baseline.
