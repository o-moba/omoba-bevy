# Shard Causeway combat camera

The first playable view showed the timber deck and fog clearly. Its steep
perspective hid the bridge fascia behind the near parapet. The supplied
reference keeps the deck diagonal while exposing the arches, pennants, and
cliff just below that parapet.

The comparisons use the same hero position with the old camera, a lower
angle at the original field of view, a stronger sideways view, an
orthographic view, and longer perspective views. Orthographic projection
exposes the fascia and gives the near and far approaches the same apparent
scale. A strong sideways angle makes the lane read too flat.

The selected Green offset is `(-31, 33, 25)` with a 31° vertical field of
view. The new view aims down at about 40° and holds the playable lane at
roughly a 38° screen diagonal. It keeps about the same apparent scale at
the hero while revealing more of the stonework. Blue uses the same lens
and mirrors the offset on the horizontal plane.

The 1280 × 720 comparisons render the shipped GLB in Blender using the
game's camera transform and a reconstructed approach pose. The native
baseline identifies the former framing. The updated client was not
rebuilt because the shared build volume was below the free-space guard.
