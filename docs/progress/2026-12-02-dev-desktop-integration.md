# Dev integration for desktop testing

GitHub PRs #152 and #157 target `dev`. The Android changes recover Vulkan
descriptor allocation on Mali and send VK ID authorization to the system browser.
The RU portal callback still needs provider-side registration for end-to-end sign-in.

The ARAM branch adds offline 3×3 practice to Home. The merge preserves the current
Set 01 roster and its standard-map bot rotation. ARAM fills three set roles per
team on its single lane and keeps that arena on rematch.

On macOS, start the desktop client with `make game` from the integrated checkout.
Choose **ARAM 3×3** on Home, pick a hero, and join the match with five bots.
