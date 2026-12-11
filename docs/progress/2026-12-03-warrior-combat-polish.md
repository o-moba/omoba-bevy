# Warrior combat polish

Baseline `58ea49ca` on `origin/dev`. Task `TASK-HERO-POLISH-WARRIOR`.

Classic Warrior previously used homing damage projectiles. His auto-attack
admitted at 4 units, with 12, 10 and 14 rank-one units for Q, E and R.
Basic attacks and Q/E/R now resolve after 140, 130, 220 and 380 ms in both
Classic and Shard Causeway. Each uses 4 units plus the target radius at
admission and again at contact. The shorter reach in Classic requires Warrior
to close on targets. Costs, cooldowns, damage coefficients and Classic's
Magic mitigation on the three offensive skills retain their existing values.
Shard Causeway retains Physical mitigation.

Q is Guard Bash. Its stable ID remains `shield_bash`. The default Forge Sword
and existing compatible hammer props follow the animated rig. The auto-attack,
Heroic Strike and Rampage add short weapon-space trails near contact.
Confirmed hits drive impact feedback. Battle Rally uses the existing resource
rules, and its additional heal cue requires a positive heal receipt.

The repository audio fallback is reproducible with `scripts/build_audio_palette.py`.
The owner approved six ElevenLabs SFX v3 replacements in the matched native
Classic mix and confirmed commercial eligibility at generation. The approved
files and provider notice are staged in the task's private asset tree for
incorporated game use. The audio budget and receipt cursor govern attacks,
casts and heals.

Native evidence on macOS uses the English 1280 × 720 profile. Classic
loopback, Offline Practice, Shard Causeway, and the isolated Warrior phase
checks ran. The phase run recorded four contact hits, a 24 HP self-heal and
up to 37 live particles per skill. Under the controlled three-unit balance
probe, median Warrior time to kill was 7.37 s at level one and 2.86 s at
level ten. The five-minute macOS bot trace changed as expected for the
legacy roster. Ubuntu 24.04 amd64, glibc 2.39, reproduced the CI fingerprint
and passed all 243 common-library tests with the required trace enabled.
The advanced-mid scenario matched the previous trace on both platforms.

The full roster audit and verification artifacts are in
`.agent/tasks/TASK-HERO-POLISH-WARRIOR/`. Native probe frames show four
skills at normal speed and the basic attack at quarter speed, with contact
receipts for the four strikes. A matched 1× loopback confirmed Rampage
misses when the target walks out during the windup. The baseline projectile
dealt 71.67 HP at 6.04 units against the same retreat. Both stationary
controls dealt 71.67 HP. Matched panel-free 1× Classic videos cover all
five actions, including 18 HP restored after a real Mage hit. Matched
Classic and Shard Causeway videos include each native client's actual
rendered stereo mix. Action-marked waveform comparisons cover all five
Classic actions and the rejected basic order. A separate Rampage replay
corroborates windup during a miss and impact on the confirmed hit, with
one accepted sequence after each immediate repeat. The paired twelve-strike Combat Test recorded CPU opaque-pass intervals
of 20.84 → 21.27 ms median and 23.54 ms p95 on both builds. Both returned
to zero authoritative projectiles in the two-second idle tail.
The matched staged Q peak changed from 18 to 12 active particle slots,
and both W settled readbacks had zero. The opt-in repeated-occupancy
sampler completed the steady, paired native replay with the licensed
audio overlay on the candidate. It records 12 matching damage results,
29 → 27 peak live particles of 256, and 1.282 → 1.498 s
of sustained zero occupancy in the idle tail. CPU opaque-pass p95 was
20.30 → 20.45 ms. The existing Chinese display font gap pre-dates this pass.
