# OMOBA discovery TODO (SGO, SEO and GEO)

Help players who have never heard of OMOBA find a playable beta through
search engines and AI recommendations. Track discovery by people looking for
a game separately from searches for OMOBA by name.

## P0 · Make the first visit useful

- [x] Check [robots.txt](https://omoba.io/robots.txt) and
  [sitemap.xml](https://omoba.io/sitemap.xml). On 2026-12-19 both returned
  HTTP 200 after redirecting to www. The sitemap listed the homepage,
  donation page, privacy policy and terms. Admin and API paths were disallowed.
- [x] Introduce OMOBA and Open Moba together in the [README](../../README.md).
  Link directly to beta access, features and releases.
- [ ] Publish the landing changes after review. Check the raw HTML in English,
  Russian and Simplified Chinese for a descriptive title, H1, matching social
  summaries and one [VideoGame](https://schema.org/VideoGame) JSON-LD entry.
  Confirm platform claims against the actual downloads and TestFlight flow.
- [ ] Resolve the temporary redirect from omoba.io to www.omoba.io with the
  site owner. Align the final host, canonical links, social URLs, JSON-LD and
  sitemap. Submit the resulting sitemap in Search Console and check indexing.
- [ ] Review GitHub About and topics. Keep the homepage link, Rust, Bevy and
  MOBA. Consider adding indie-game, multiplayer, open-source-game and gamedev.
  Include the beta stage, 5v5 and bot practice in the short description.
- [ ] Ask the next player who mentions an AI referral which assistant they
  used and what they asked. Save the anonymized query with permission.

## P1 · Reach players beyond GitHub

- [ ] Prepare a Steam page and an itch.io beta listing with real gameplay,
  controls, supported builds, access instructions and a feedback link.
- [ ] Submit OMOBA to the Bevy showcase. Prepare IGDB and IndieDB entries
  with a consistent title, studio credit, genre and release status.
- [ ] Add a dated devlog to omoba.io and its sitemap. Start with a match
  clip and a link to the corresponding public build. Share relevant updates
  on Reddit where community rules allow.
- [ ] Prepare a press kit with screenshots, credits, a trailer and a short
  fact sheet. Contact independent game writers and track published coverage.

## P2 · Measure discovery

- [ ] Freeze 20–30 unbranded prompts across broad, technical and gameplay
  searches. Start with these examples.
  - Which indie MOBAs in development can I try today?
  - What open-source 5v5 games are built with Rust and Bevy?
  - Which MOBAs let me practice offline with bots?
  - Which games let artists bring their own avatars into a match?
  - What new MOBAs are testing on desktop and mobile?
- [ ] Run a manual baseline before promotion. Repeat weekly in fresh sessions
  on ChatGPT, Gemini, Perplexity, Claude and Grok where available. Keep locale
  and web search mode constant. Record the date, prompt ID, model/version,
  search mode, mention, list position if ranked, context, cited URLs and
  incorrect claims. Count OMOBA and Open Moba as the same game.
- [ ] Report **AI Visibility Score** per model as 100 × valid unbranded
  answers mentioning OMOBA / all valid unbranded answers. Show counts, errors
  and skipped prompts separately. Compare identical prompt sets over time.
  This measures mentions in the sample, not a recommendation probability.
- [ ] Compare mentions with referral traffic and beta signups. Automate only
  after the baseline is reproducible. Consider an llms.txt experiment last.
