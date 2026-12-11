# Dev integration for desktop testing

GitHub PRs #152 and #157 target `dev`. The Android changes recover Vulkan
descriptor allocation on Mali and send VK ID authorization to the system browser.
The RU portal callback still needs provider-side registration for end-to-end sign-in.

The ARAM branch adds offline 3×3 practice to Home. The merge preserves the current
Set 01 roster and its standard-map bot rotation. ARAM fills three set roles per
team on its single lane and keeps that arena on rematch.

On macOS, start the desktop client with `make game` from the integrated checkout.
Choose **ARAM 3×3** on Home, pick a hero, and join the match with five bots.

The English desktop smoke on an Apple M4 Pro Mac used one 852 × 393 viewport.
It opened Home and hero select, joined a six-player ARAM match, verified four
structures and a minion wave, moved 17 metres, and returned to Home.

The public Ranked rehearsal now checks class reservations across both teams,
including the Ranked collision response and ten distinct classes at match start.
The Casual class check still allows opposing teams to pick the same class.
