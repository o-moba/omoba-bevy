#!/usr/bin/env python3
"""Bake local glTF rotations for Warrior's three four-joint cape chains.

Run with python3 scripts/bake_warrior_cape.py after changing the shared
motion library. Each track uses its body's sample times. The ordered joint
indices live in the GLB skin's omobaCapeV1 extra.
"""

import argparse
import json
from math import cos, radians, sin, tau
from pathlib import Path

from retarget_animations import qconj, qmul, qnorm, qslerp

ANIMATIONS = Path(__file__).resolve().parents[1] / "client/assets/animations"
OUTPUT = ANIMATIONS / "warrior-cape-v1.json"


def angles(pitch, yaw, roll):
    x, y, z = (radians(degrees) * 0.5 for degrees in (pitch, yaw, roll))
    return qmul(qmul((0, sin(y), 0, cos(y)), (sin(x), 0, 0, cos(x))),
                (0, 0, sin(z), cos(z)))


def bake(name, clip):
    # Set 01 faces -Z. The small pitch matches the hand axis of the rest rig.
    align = angles(-3.18, 0, 0)
    align = qmul(align, angles(0, 180, 0))
    tracks = [[] for _ in range(12)]
    # Let the chest turn inside the fabric. The free end streams aft on a
    # sprint, while the near fold still picks up some of the shoulder swing.
    travel = {"walk": 0.48, "run": 1.0}.get(name, 0.0)
    for time, delta in zip(clip["times"], clip["world_rotation_deltas"]["upperChest"]):
        chest = qmul(qmul(align, delta), qconj(align))
        cycle = time / clip["duration"]
        phase = tau * (cycle if clip["looping"] else time / 2.5)
        # From the raised crest to the windward fold and the long lower tail.
        for panel in range(3):
            parent = chest
            for joint in range(4):
                reach = (joint + 1) / 4
                lag = joint * (1.04 + 0.22 * travel) + panel * 0.48
                gust = sin(phase - lag)
                ripple = sin(2 * phase - lag * 1.38 + 0.8)
                amplitude = (0.38 + reach) * (1 + 0.38 * travel)
                if name == "death":
                    amplitude *= max(0, 1 - 2 * cycle)
                bend = angles(
                    -amplitude * (5 * gust + 3 * ripple),
                    amplitude * (9 * cos(phase - lag) + 3 * ripple),
                    -amplitude * (11 * gust + 6 * ripple),
                )
                tangent = chest
                if travel:
                    # Lift the near fold over the returning elbow, then let the
                    # weight of the hem take over farther down the chain.
                    lift = max(0, cos(phase + 0.3)) ** 3 * (1 - reach) * travel
                    pitch = (-38, -22, -11, -6)[joint] - 3 * panel
                    stream = angles(pitch, 39 - 7 * panel, -4 - 24 * lift)
                    follow = (0.49 + 0.51 * reach ** 0.5) * travel
                    tangent = qslerp(chest, stream, follow)
                world = qmul(bend, tangent)
                local = qnorm(qmul(qconj(parent), world))
                if local[3] < 0:
                    local = tuple(-v for v in local)
                tracks[panel * 4 + joint].append([round(v, 6) for v in local])
                parent = world
    if clip["looping"]:
        for track in tracks:
            track[-1] = track[0]
    return tracks


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    motion = json.loads((ANIMATIONS / "humanoid-motion-v1.json").read_text())
    tracks = {name: bake(name, clip) for name, clip in motion["clips"].items()}
    data = json.dumps(tracks, separators=(",", ":")) + "\n"
    if args.check:
        if OUTPUT.read_text() != data:
            raise SystemExit("Warrior cape needs rebaking")
    else:
        OUTPUT.write_text(data)


if __name__ == "__main__":
    main()
