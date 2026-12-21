.DEFAULT_GOAL := help

.PHONY: compatibility-manifest compatibility-check help server server-dev practice practice-server game game2d start start-release play play-bots bots stop restart verify-task-12 verify-gameplay verify-public-mvp iphone-check iphone iphone-box android-check android android-universal rustore rustore-check check fmt fmt-check lint check-no-qa test test-scripts test-postgres test-postgres-harness release-check release-all release-publish release-local release-mac release-linux release-android release-ios release-testflight release-ci release-draft release-notes release-dev release-markets release-ru release-ru-preflight release-ru-publish release-ru-verify-downloads showcase demo-video trailer-clips sdk-pin-check

# ---------------------------------------------------------------------------
# Match modes (TASK-22)
#
#   release (default) - production-like: the match forms to a full 5v5
#                       roster with server-assigned balanced teams before it
#                       starts. A solo player waits in "Searching for match".
#   dev               - local development ONLY: the first join starts the
#                       match immediately and the client-chosen team is
#                       honored. Never ship this mode.
#
#   practice          - solo start; server bots fill vacant seats and late
#                       humans replace them. Local results, no ranked credit.
#
# Env vars: OMOBA_MATCH_MODE=release|dev|practice, OMOBA_TEAM_SIZE=<players per team,
# default 5>, SERVER_ADDR (server bind), GAME_SERVER_ADDR (client target),
# OMOBA_AUTOJOIN=<class>:<avatar|->:<team> (client joins without UI).
# ---------------------------------------------------------------------------

GAME_SERVER_ADDR ?= 127.0.0.1:4000
LOCAL_SERVER_ADDR ?= 127.0.0.1:4000
IPHONE_OUTPUT ?= builds/iphone
ANDROID_OUTPUT ?= target/mobile/android
ANDROID_SERVER ?=
SDK_BRANCH ?=
SHOWCASE_OUTPUT ?= builds/showcase
DEMO_OUTPUT ?= builds/demo
UI_AUDIT_OUTPUT ?= ../omoba-ui/captures/$(shell date +%F)

# Bare make is discovery only; game and toolchain processes start explicitly.
help: ## Show commands, common overrides and documentation
	@awk 'BEGIN { FS = ":.*## "; print "Open Moba - play, create, build together\n" } /^[a-zA-Z0-9_-]+:.*## / { printf "  make %-19s %s\n", $$1, $$2 } END { print "\nOverrides:"; print "  make practice LOCAL_SERVER_ADDR=127.0.0.1:4010"; print "  make practice-server LOCAL_SERVER_ADDR=0.0.0.0:4000"; print "  make game GAME_SERVER_ADDR=192.168.1.10:4000"; print "  make bots BOTS=4 BOTS_SERVER=127.0.0.1:4000"; print "  make iphone IPHONE_OUTPUT=builds/iphone"; print "  make android ANDROID_SERVER=192.168.1.10:4000"; print "  make android-universal   # arm64-v8a + armeabi-v7a + x86_64 in one APK"; print "\nDocs: README.md, RUNBOOK.md, mobile/ios/README.md, mobile/README.md"; print "TestFlight: mobile/ios/TESTFLIGHT.md (separate signing/upload steps)"; print "Android needs ANDROID_HOME (SDK) and ANDROID_NDK_HOME (NDK r27+) set first"; print "SDK: https://github.com/ekza-space/ekza-bevy-sdk" }' $(MAKEFILE_LIST)

# ---------------------------------------------------------------------------
# Quality gate. `make check` is what CI runs (.github/workflows/ci.yml); run it
# before pushing. The harness suite is separate because it launches servers.
# ---------------------------------------------------------------------------
check: fmt-check lint check-no-qa test test-scripts ## Run the full CI gate locally (format, clippy, tests, script tests)

fmt: ## Format every crate
	cargo fmt --all

fmt-check: ## Fail on unformatted code
	cargo fmt --all -- --check

lint: ## Clippy across the workspace with warnings as errors
	cargo clippy --workspace --all-targets --no-deps -- -D warnings

check-no-qa: ## Clippy on the client library without the default `qa` feature
	cargo clippy -p client --lib --no-deps --no-default-features -- -D warnings

test: ## Rust unit and integration tests (harness excluded; see verify-gameplay)
	cargo test --workspace --locked --exclude harness

.PHONY: product-health product-release-check
product-health: ## Check deployed services without player credentials or writes
	python3 scripts/product_health.py

product-release-check: ## Compare both lobbies with this checkout and require complete rollout
	@set -eu; manifest=$$(mktemp); trap 'rm -f "$$manifest"' EXIT; \
	  $(MAKE) --no-print-directory -s compatibility-manifest > "$$manifest"; \
	  python3 scripts/product_health.py --strict --contract "$$manifest"

test-scripts: ## Python launcher, packaging, asset-gate and iOS tooling tests
	python3 -m unittest discover -s scripts -p 'test_*.py'
	python3 -m unittest discover -s mobile/ios -p 'test_*.py'

# Not part of `check`: needs a disposable PostgreSQL database, for example
#   OMOBA_TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1/omoba_test make test-postgres
# Migrates it, creates the restricted runtime roles from account-api/ops/grants.sql
# and runs career-store, account-api and server tests with --include-ignored.
# CI runs the same script in the `postgres` job.
test-postgres: ## PostgreSQL-backed tests (set OMOBA_TEST_DATABASE_URL to a disposable database)
	python3 scripts/postgres_tests.py

# Complete opt-in loopback gate. Uses the existing assigned cargo cache, builds
# the server/tools, prepares fresh API-enrolled private keys, exercises real
# admission/registration and public gameplay, then removes those private keys.
POSTGRES_HARNESS_OUT ?= .agent/postgres-harness-$(shell date +%Y%m%d-%H%M%S)
test-postgres-harness: ## Opt-in PostgreSQL admission, registration and full Ranked/public journeys
	python3 scripts/postgres_harness.py --output "$(POSTGRES_HARNESS_OUT)"

# Not part of `check`: reads the SDK's GitHub repository. Cargo fetches the pinned
# ekza-bevy-sdk commit from there, so a commit only in a local checkout or in
# ~/.cargo/git builds here and fails CI and fresh clones. Run before opening a PR
# that moves the pin; SDK_BRANCH=dev (or main) before merging into that branch.
sdk-pin-check: ## Check the pinned ekza-bevy-sdk commit is on an SDK branch (SDK_BRANCH=dev: merged there)
	python3 scripts/check_sdk_pin.py $(if $(SDK_BRANCH),--branch "$(SDK_BRANCH)")

# Physical iOS package; install the Rust iOS target and select Xcode first.
# Optional signing with existing credentials is documented in mobile/ios/README.md.
iphone-check: ## Check physical iPhone build prerequisites (Xcode + Rust target)
	python3 mobile/ios/build_device.py --check

iphone: ## Build an unsigned physical iPhone package into builds/iphone
	python3 mobile/ios/build_device.py --output "$(IPHONE_OUTPUT)"

iphone-box: ## Build an unsigned physical iPhone package into a timestamped builds/iphone-* folder
	python3 mobile/ios/build_device.py --output "builds/iphone-$$(date +%Y%m%d-%H%M%S)"

# Physical Android package (arm64 debug APK); install the Rust Android target,
# an Android SDK (platforms;android-35, build-tools;35.0.0) and NDK r27+ first.
# ANDROID_HOME/ANDROID_SDK_ROOT and ANDROID_NDK_HOME are picked up automatically;
# see mobile/README.md for the one-time setup this depends on.
rustore: ## Build the unsigned RU-only Android release for RuStore (arm64)
rustore-check: ## Check RuStore toolchain, package and version code without building
rustore rustore-check:
	$(if $(strip $(ANDROID_SERVER)),$(error RuStore does not allow ANDROID_SERVER))
	python3 mobile/android/build.py --channel rustore --unsigned --output "$(ANDROID_OUTPUT)/rustore" $(if $(VERSION_CODE),--version-code "$(VERSION_CODE)") $(if $(filter rustore-check,$@),--check)

android-check: ## Check Android SDK/NDK/Rust target build prerequisites
	python3 mobile/android/build.py --check

.PHONY: android-diagnose
android-diagnose: ## Read Android device/ABI/GPU and OMOBA crash evidence (requires authorized adb)
	python3 scripts/android_diagnose.py

android: ## Build a locally-signed debug Android APK (arm64 only); optional ANDROID_SERVER=host:port bakes in an initial server address
	python3 mobile/android/build.py --output "$(ANDROID_OUTPUT)" $(if $(ANDROID_SERVER),--server "$(ANDROID_SERVER)")
	@echo "APK: $(ANDROID_OUTPUT)/omoba-$$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)-android-arm64-debug.apk"

# Same as `android`, but bundles arm64-v8a + armeabi-v7a + x86_64 into one APK.
# Slower to build and a bigger file; only worth it when a tester's device ABI
# is unknown or confirmed non-arm64 (arm64-v8a alone already covers nearly
# every real phone/tablet from the last decade).
android-universal: ## Build a debug APK with arm64-v8a + armeabi-v7a + x86_64 in one package
	python3 mobile/android/build.py --output "$(ANDROID_OUTPUT)" --universal $(if $(ANDROID_SERVER),--server "$(ANDROID_SERVER)")
	@echo "APK: $(ANDROID_OUTPUT)/omoba-$$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)-android-universal-debug.apk"

# Run the game server in RELEASE match mode (matches form to 5v5 before starting).
server: ## Game server with full-roster matchmaking by default
	cargo run -p server

# Run the game server in DEV match mode (first join starts the match immediately).
server-dev: ## Development server; first player starts the match
	OMOBA_MATCH_MODE=dev cargo run -p server

# Native bot practice: build current sources, supervise this server and client.
# No external harness bots; closing the client stops only this session's server.
practice: ## Play locally with native server bots; no database or wallet needed
	python3 scripts/play_local.py --mode practice --bind "$(LOCAL_SERVER_ADDR)"

# Server-only practice, suitable for late joining testers. Ctrl+C stops this host.
practice-server: ## Host native bot practice; humans replace bots as they join
	SERVER_ADDR="$(LOCAL_SERVER_ADDR)" OMOBA_MATCH_MODE=practice cargo run -p server --locked

# Run a single game client (env: GAME_SERVER_ADDR, default 127.0.0.1:4000)
game: ## Desktop client; set GAME_SERVER_ADDR for another host
	GAME_SERVER_ADDR=$(GAME_SERVER_ADDR) cargo run -p client

# Run one client in the genuine orthographic XY renderer.  The inline mode
# assignment intentionally overrides any conflicting caller environment.
# GAME_SERVER_ADDR is inherited exactly like `make game`.
game2d: ## Desktop client with the orthographic 2D renderer
	GAME_SERVER_ADDR=$(GAME_SERVER_ADDR) OMOBA_PLAYER_VISUAL_MODE=sprite2d cargo run -p client

# DEV quick-start: dev-mode server and two clients for single-machine testing.
# Instant match start, no matchmaking gate. Server and first client run in the
# background; second client runs in the foreground. Clean up with `make stop`.
start: ## Legacy dev server + two clients; use stop afterwards
	OMOBA_MATCH_MODE=dev cargo run -p server &
	cargo run -p client &
	cargo run -p client

# RELEASE-like start: release-mode server in the background plus one client in
# the foreground. The client waits in matchmaking until the roster is full —
# fill the remaining seats with `make bots` from another terminal.
start-release: ## Legacy full-roster server + one client; fill seats with bots
	cargo run -p server &
	cargo run -p client

# Build current locked sources once, then start a local 3D release 5v5 with
# nine bots. Choose a hero and Join. Closing the client or pressing Ctrl+C
# stops this session's server and bots. Override LOCAL_SERVER_ADDR if needed.
play: ## Supervised 5v5 matchmaking demo with nine external harness bots
	python3 scripts/play_local.py --bind "$(LOCAL_SERVER_ADDR)"

play-bots: play ## Alias for play

# Fill bots for a running server: joins BOTS players (default 9) that queue,
# then push their lanes and fight (simple lane AI) so one developer can form
# and actually play a full 5v5 match.
# Usage: make bots [BOTS=4] [BOTS_SERVER=127.0.0.1:4000]
BOTS ?= 9
BOTS_SERVER ?= 127.0.0.1:4000
BOTS_PUBLIC ?= 0
BOTS_PREFERENCE ?= humans_only
bots: ## Join external harness bots to an existing server
	cargo run -p harness --bin bots -- --count $(BOTS) --server $(BOTS_SERVER) $(if $(filter 1,$(BOTS_PUBLIC)),--public --preference $(BOTS_PREFERENCE))

# Terminate any running server, client, and bot processes started above.
stop: ## Stop matching local dev processes (broad legacy cleanup)
	-pkill -f 'cargo run -p server' 2>/dev/null || true
	-pkill -f 'cargo run -p client' 2>/dev/null || true
	-pkill -f 'cargo run -p harness --bin bots' 2>/dev/null || true
	-pkill -f 'target/debug/server' 2>/dev/null || true
	-pkill -f 'target/debug/client' 2>/dev/null || true
	-pkill -f 'target/debug/bots' 2>/dev/null || true

# Kill existing processes then start a fresh dev stack.
restart: stop ## Legacy stop, then start
	sleep 1
	$(MAKE) start

# TASK-12: live UDP matrix harness (M1/M2/M3). Requires built server binary.
verify-task-12: ## Build server and run the live UDP QA matrix
	cargo build -p server
	python3 scripts/verify_task_12_qa_matrix_live_udp.py

# Headless gameplay + matchmaking harness: builds the server, then drives it
# with bot clients over UDP to assert gameplay rules (god mode, movement
# clamp, skill gating) and release-mode match formation (TASK-22).
# No GPU, no human. Runs sequentially so spawned servers do not contend.
verify-gameplay: ## Build server and run headless gameplay/matchmaking checks
	cargo build -p server
	cargo test -p harness -- --test-threads=1

# Not part of `check`: needs a disposable PostgreSQL database in OMOBA_TEST_DATABASE_URL
# (as test-postgres), which it migrates first. Runs the public-protocol probe
# (scripts/test_public_mvp.mjs, docs/public-mvp.md) twice against a loopback lobby built
# from this checkout: the lifecycle scenario, then a short mixed Ranked/Casual/vs Bots
# load. Reports land in PUBLIC_MVP_OUT. CI's `postgres` job runs the same target.
PUBLIC_MVP_OUT ?= $(or $(CARGO_TARGET_DIR),target)/public-mvp
PUBLIC_MVP_PROBE = HARNESS_SERVER_BIN="$(or $(CARGO_TARGET_DIR),target)/debug/server" node scripts/test_public_mvp.mjs
verify-public-mvp: ## Public-protocol probe: lifecycle + mixed load (set OMOBA_TEST_DATABASE_URL to a disposable database)
	@test -n "$(OMOBA_TEST_DATABASE_URL)" || { echo "verify-public-mvp: set OMOBA_TEST_DATABASE_URL to a disposable PostgreSQL database" >&2; exit 2; }
	cargo build --locked -p server
	OMOBA_DATABASE_URL="$(OMOBA_TEST_DATABASE_URL)" cargo run --locked -q -p omoba-account-api -- migrate
	$(PUBLIC_MVP_PROBE) --scenario=lifecycle --output="$(PUBLIC_MVP_OUT)/lifecycle"
	$(PUBLIC_MVP_PROBE) --mix=humans_only:10,quick:5,bot_practice:2 --max-wait-secs=60 --seconds=5 --output="$(PUBLIC_MVP_OUT)/mixed"

# ---------------------------------------------------------------------------
# Releases (docs/RELEASING.md). Artifacts go to dist/v<version>/.
# RELEASE_SERVER=host:port compiles the initial server address into clients.
# ---------------------------------------------------------------------------
RELEASE_SERVER ?=
RELEASE_FLAGS = $(if $(RELEASE_SERVER),--server $(RELEASE_SERVER),)

release-check: ## Which release platforms this computer can build
	python3 scripts/release.py check

# Full playtest release on an Apple-silicon Mac: macOS, Windows (cargo-xwin),
# Linux (Docker, offline fallback), universal Android APK and a signed iPhone
# archive, all pointed at the live server, into dist/v<version>/ with checksums.
# The iPhone archive opens in Xcode Organizer when command-line upload is refused.
PROD_SERVER ?= 77.246.105.57:4000
release-all: ## All five platforms on this Mac for PROD_SERVER into dist/v<version>/ (needs ~20 GB free)
	OMOBA_ANDROID_UNIVERSAL=1 python3 scripts/release.py check
	OMOBA_ANDROID_UNIVERSAL=1 python3 scripts/release.py build all --server $(PROD_SERVER)

release-publish: ## Pin dist/v<version>/ packages to IPFS (needs PINATA_JWT) and verify the downloads
	OMOBA_ANDROID_UNIVERSAL=1 python3 scripts/release.py publish

# Market builds (docs/markets.md): one market per package set, own servers,
# settings folder and package names. RU = free game, no Ekza, VK ID sign-in.
release-markets: ## Print every market's features, servers and platforms
	python3 scripts/release.py markets

release-ru-preflight: ## Check that the RU lobby, Account API and portal answer
	python3 scripts/release.py preflight --market ru

release-ru: ## RU market packages (macOS, Windows, Linux, Android) and the RU server bundle into dist/v<version>-ru/
	OMOBA_ANDROID_UNIVERSAL=1 python3 scripts/release.py check
	OMOBA_ANDROID_UNIVERSAL=1 python3 scripts/release.py build all --market ru $(RELEASE_FLAGS)

# LR-23: the RU packages live on the RU host (Caddy serves ops/vps/ru/README.md#downloads);
# IPFS is the mirror. The rsync target is the RU VPS alias and its downloads folder.
RU_DOWNLOADS_TARGET ?= $(or $(RU_HOST),vds-ru):/opt/omoba-ru/downloads
release-ru-publish: ## Upload dist/v<version>-ru/ packages to the RU download host, pin the IPFS mirror (needs PINATA_JWT), write releases.json
	OMOBA_ANDROID_UNIVERSAL=1 python3 scripts/release.py publish --market ru --rsync-target "$(RU_DOWNLOADS_TARGET)"
	python3 scripts/release.py catalog --market ru

release-ru-verify-downloads: ## Download every package the RU portal lists (and its mirror) and check host, status and SHA-256
	python3 scripts/release.py verify-downloads --market ru

release-local: ## Build every package this computer can (macOS, iPhone archive, Linux via Docker, Android if SDK)
	python3 scripts/release.py build all $(RELEASE_FLAGS)

release-mac: ## macOS Apple-silicon Omoba.app zip
	python3 scripts/release.py build macos $(RELEASE_FLAGS)

release-linux: ## Linux x64 client + practice server tarball (Docker on macOS)
	python3 scripts/release.py build linux $(RELEASE_FLAGS)

release-android: ## Android arm64 APK (needs ANDROID_HOME + NDK)
	python3 scripts/release.py build android $(RELEASE_FLAGS)

release-ios: ## iPhone App Store archive + .ipa (no upload)
	python3 scripts/release.py build ios $(RELEASE_FLAGS)

release-testflight: ## iPhone build uploaded to App Store Connect / TestFlight
	python3 scripts/release.py build ios --upload $(RELEASE_FLAGS)

release-ci: ## Run the GitHub release workflow: macOS, Windows, Linux, Android -> draft release
	python3 scripts/release.py ci $(RELEASE_FLAGS)

release-draft: ## Upload local dist/ packages to a DRAFT GitHub release
	python3 scripts/release.py draft

release-notes: ## Print release notes for the current version
	python3 scripts/release.py notes

# DEV-contour tester packages (desktop only) into dist/v<version>-dev/: dev lobby
# lobby.dev.omoba.io:4100 (DEV_SERVER=<dev VPS IPv4>:4100 without DNS), dev registry,
# own settings folder. See ops/vps/dev/README.md.
DEV_SERVER ?=
release-dev: ## DEV tester packages (macOS/Windows/Linux this Mac can build) for the dev contour
	python3 scripts/release.py build all --contour dev $(if $(DEV_SERVER),--server $(DEV_SERVER),)

# Staged native screenshots for the website, stores and README: desktop and
# phone-preview scenes (hero select, lane fight, shop) from a local dev build.
# Needs a GPU window for a few minutes. Scenes live in scripts/capture_showcase.py.
showcase: ## Capture staged desktop/phone screenshots into SHOWCASE_OUTPUT (default builds/showcase)
	python3 scripts/capture_showcase.py --build --output $(SHOWCASE_OUTPUT)

# Short gameplay demo video (desktop lane fight with targeting, Warden jungle,
# phone controls) recorded from live practice matches; needs ffmpeg with
# drawtext (brew install ffmpeg-full). Clips live in scripts/record_demo.py.
demo-video: ## Record the gameplay demo video into DEMO_OUTPUT (default builds/demo)
	python3 scripts/record_demo.py --build --output $(DEMO_OUTPUT)

# Clean 60 fps clips for the second trailer: frame-stepped captures of the
# offline practice (no server), one frame per 1/60 s of game time at any
# resolution, slower than real time. See promo/trailer-v2-2026-10-05/README.md.
trailer-clips: ## Record the v2 trailer clips into DEMO_OUTPUT (frame-stepped 60 fps)
	python3 scripts/record_demo.py --profile v2 --build --output $(DEMO_OUTPUT)

# Every reachable UI screen on desktop and phone, filed by area for the
# omoba-ui design workspace (next to this repo). Needs a GPU window ~30 min.
ui-audit: ## Capture all UI screens (desktop + phone) into UI_AUDIT_OUTPUT (default ../omoba-ui/captures/<date>)
	python3 scripts/capture_ui_audit.py --build --output $(UI_AUDIT_OUTPUT)

# Stable pre-game compatibility check. Save the manifest beside each artifact.
compatibility-manifest: ## Print this source build's JSON compatibility manifest
	cargo run --locked --quiet -p shared --example compatibility -- manifest

compatibility-check: ## Probe GAME_SERVER_ADDR against COMPATIBILITY_MANIFEST
	@test -n "$(COMPATIBILITY_MANIFEST)" || (echo 'Set COMPATIBILITY_MANIFEST to the artifact compatibility.json'; exit 1)
	cargo run --locked --quiet -p shared --example compatibility -- check "$(GAME_SERVER_ADDR)" "$(COMPATIBILITY_MANIFEST)"
