"""Build the offline index from the native UI map and validate the design inventory."""
import argparse
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = ROOT / "client/src"

# Each entry is rendered explicitly. No catch-all for a new native frame.
GROUPS = {
    "Start & home": {
        "start": "boot region legal legal-doc region-restart",
        "home": "home mode-select home-help-closed offline-home offline-return-home gamepad",
        "notice": "lobby-news connection-states resume-match update-available update-required "
                  "server-entry invitation protection-prompt",
        "guide": "home-help hud-help",
    },
    "Heroes & appearance": {
        "picker": "favorite offline-hero-picker shard-picker hero-select hud-entry hero-select-rejection",
        "appearance": "collection collection-included avatar-studio face weapons avatar-motion",
        "account": "ekza-account wallet",
        "aura": "supporter-solar supporter-lunar supporter-verdant",
        "card": "profile-card",
    },
    "Party & queue": {
        "party": "party-lobby party-stage-solo party-stage-three party-stage-five "
                 "party-stage-rotated party-stage-social-scroll party-lobby-members",
        "queue": "searching searching-real",
        "draft": "draft party-stage-draft ranked-draft draft-avatars draft-weapons draft-locked draft-error",
        "loading": "loading-shell prematch-countdown loading-teams party-stage-countdown "
                   "party-stage-loading loading-failed",
    },
    "On the field": {
        "battle": "in-match-first hud offline-practice offline-target offline-reentered-wildspark "
                  "hud-shop-closed scoreboard-closed target-hero target-minion target-structure "
                  "target-neutral hud-lane-fight skill-description respawn-defeat shard-hud",
        "score": "scoreboard phone-target-scoreboard shard-score",
        "shop": "shop shop-purchase shop-away",
        "social": "chat reaction-wheel reaction-bubble offline-local-chat",
        "notice": "reconnect sculpture vote-remake vote-surrender",
    },
    "Results & career": {
        "result": "post-match result post-match-real defeat interrupted",
        "career": "career-sign-in career-profile career-friends-code career-friends-list career-friend-profile "
                  "career-history career-result career-result-bottom career-website career-devices "
                  "career-protect recovery-codes recovery-entry leaderboard",
    },
    "Menu & controls": {
        "menu": "game-menu offline-game-menu match-menu offline-practice-controls",
        "settings": "settings-sound settings-graphics settings-camera settings-hud "
                    "settings-language settings-about",
        "debug": "debug-tools debug-console debug-hud combat-test",
    },
}

# Additional design states outside the current capture contract.
EXTRAS = {
    "boot": ("Preparing the arena", "frontend/boot"),
    "legal": ("Before you play", "legal"),
    "legal-doc": ("Document links", "legal"),
    "region": ("Account region", "account_region"),
    "region-restart": ("Switch account region", "account_region"),
    "career-sign-in": ("Sign in", "career_devices"),
    "mode-select": ("Choose game mode", "frontend/home"),
    "lobby-news": ("Regional news", "frontend/home/announcements"),
    "resume-match": ("Resume a match", "frontend/home"),
    "update-available": ("Optional update", "update"),
    "update-required": ("Required update", "update"),
    "server-entry": ("Server address", "mobile_ui"),
    "invitation": ("Incoming party invite", "frontend/home"),
    "protection-prompt": ("Protect progress prompt", "career_protection"),
    "favorite": ("Favorite hero", "team/practice_picker"),
    "shard-picker": ("Shard Causeway · pick", "team/practice_picker"),
    "collection-included": ("Included heroes", "frontend/collection"),
    "avatar-motion": ("Avatar animation preview", "frontend/collection"),
    "face": ("Hero face", "frontend/collection/face"),
    "weapons": ("Equipped weapons", "frontend/collection"),
    "ekza-account": ("Connect Ekza", "ekza_account"),
    "wallet": ("Optional wallet", "ekza_account"),
    "ranked-draft": ("Ranked draft", "frontend/draft/ranked"),
    "draft-avatars": ("Draft · avatars", "frontend/draft"),
    "draft-weapons": ("Draft · weapons", "frontend/draft"),
    "draft-locked": ("Draft · locked", "frontend/draft"),
    "draft-error": ("Draft · roster changed", "frontend/draft"),
    "loading-failed": ("Connection problem", "frontend/loading"),
    "shard-hud": ("Shard Causeway · HUD", "match_hud"),
    "shard-score": ("Shard Causeway · score", "edge_hud"),
    "shop-away": ("Shop · outside sanctuary", "shop"),
    "reconnect": ("Match recovery", "net/recovery_ui"),
    "sculpture": ("Community sculpture", "sponsorship/info"),
    "vote-remake": ("Remake vote", "pause_menu/match_votes/prompt"),
    "vote-surrender": ("Surrender vote", "pause_menu/match_votes/prompt"),
    "defeat": ("Defeat & rematch", "frontend/postmatch"),
    "interrupted": ("Interrupted match", "frontend/postmatch"),
    "recovery-codes": ("Recovery codes", "career_protection"),
    "recovery-entry": ("Recover account", "career_protection"),
    "leaderboard": ("Rating & leaderboard", "frontend/home"),
    "match-menu": ("Online match menu", "pause_menu"),
    "settings-camera": ("Settings · camera", "pause_menu"),
    "settings-hud": ("Settings · HUD layout", "pause_menu"),
    "settings-about": ("Settings · about", "pause_menu"),
    "debug-console": ("Debug console", "debug/console"),
    "debug-hud": ("Debug HUD", "debug/hud"),
}

# Pair native variants with examples. Fail on an unreviewed new tab or modal.
ENUMS = {
    ("frontend/mod", "AppScreen"): {
        "Home": "home", "Lobby": "party-lobby", "Card": "profile-card",
        "Collection": "collection", "HeroSelect": "hero-select", "Searching": "searching",
        "Draft": "draft", "Loading": "loading-shell", "InMatch": "hud", "PostMatch": "result",
    },
    ("ui/modal", "ModalId"): {
        "GameMode": "mode-select", "Pause": "game-menu", "Career": "career-profile", "Shop": "shop",
        "Supporter": "supporter-solar", "Sculpture": "sculpture", "Scoreboard": "scoreboard",
        "ServerEntry": "server-entry", "Help": "home-help", "Legal": "legal", "Boot": "boot",
    },
    ("pause_menu", "SettingsTab"): {
        name: "settings-" + name.lower()
        for name in ("Sound", "Graphics", "Camera", "Hud", "Language", "About")
    },
    ("career", "CareerModal"): {
        "Closed": "home", "Profile": "career-profile", "History": "career-history",
        "Result": "career-result", "Friends": "career-friends-list",
        "FriendProfile": "career-friend-profile", "WebLink": "career-website",
        "SignIn": "career-sign-in", "Devices": "career-devices", "Protect": "career-protect",
    },
    ("frontend/collection", "CollectionFilter"): {
        "All": "collection", "Included": "collection-included", "Studio": "avatar-studio",
        "Weapons": "weapons", "Face": "face",
    },
    ("frontend/draft", "PickerTab"): {
        "Avatars": "draft-avatars", "Classes": "draft", "Weapons": "draft-weapons",
    },
}

TITLES = {
    "collection": "Appearance",
    "settings-language": "Settings · language",
    "debug-tools": "Debug tools",
    "respawn-defeat": "Respawn countdown",
    "hero-select-rejection": "Hero select · join rejected",
    "phone-target-scoreboard": "Phone · target & score",
    "post-match-real": "Saved match result",
    "searching-real": "Queue with players",
    "party-lobby-members": "Party invitations",
    "avatar-studio": "Studio catalogue",
    "result": "Victory",
}
TASKS = {
    "picker": "01 · 03 · 04", "score": "02", "home": "05", "appearance": "05",
    "card": "05", "guide": "06", "shop": "07", "menu": "07", "battle": "07",
    "social": "07", "settings": "08", "party": "09", "queue": "09",
    "draft": "09", "loading": "09", "result": "10", "career": "10",
    "aura": "10", "account": "10", "start": "11", "notice": "11", "debug": "12",
}


# Selector to native node/test identifier, scoped to one Rust module.
# Shared shells inherit names only where the same widget is mounted.
CONTROLS = [
    ("home offline-home offline-return-home gamepad home-help-closed", "frontend/home", {
        "HomeModePicker": '[data-do="modal/modes"]', "HomeFavorite": '.hero-link', "HomeHeroes": '.side [data-do="myHeroes"]', "HomeEditFace": '.home-face', "HomeAccount": '.utility [data-do="go/career-profile"]' , "HomePlay": '[data-do="launch"]', "HomeCollection": '[data-do="collection"]',
        "HomeHistory": '[data-do="go/career-history"]', "HomeParty": '[data-do="go/party-lobby"]',
        "PhoneMenuButton": '.utility [data-do="go/settings-sound"]',
        "PhoneHelpButton": '.utility [data-do="go/home-help"]',
    }),
    ("lobby-news update-available update-required connection-states invitation protection-prompt resume-match",
     "frontend/home", {
        "HomeNavigation": ".side nav", "HomeFavorite": ".hero-link", "HomePlayColumn": ".play",
    }),
    ("lobby-news", "frontend/home/announcements", {
        "HomeNews": ".home-notice", "HomeDismissNews": ".home-notice button",
    }),
    ("invitation", "frontend/home", {
        "HomePartyInvite": ".home-notice", "HomeAcceptInvite": ".home-notice .strong",
        "HomeDeclineInvite": '.home-notice [data-do="go/home"]',
    }),
    ("update-available", "frontend/home", {
        "HomeUpdateGet": ".home-notice .strong", "HomeUpdateLater": '.home-notice [data-do="go/home"]',
    }),
    ("update-required", "frontend/home", {
        "HomeUpdateRequired": ".home-notice", "HomeUpdate": ".play .primary",
    }),
    ("protection-prompt", "frontend/home", {
        "HomeProtect": ".home-notice .strong", "HomeProtectLater": '.home-notice [data-do="go/home"]',
    }),
    ("connection-states", "frontend/home", {"HomeDirectoryRetry": ".home-notice button"}),
    ("resume-match", "frontend/home", {"HomePlay": ".play .primary"}),
    ("mode-select", "frontend/home", {
        "HomeModeClose": '.mode-list [data-do="hide"]',
        "HomeOfflinePractice": '[data-do="mode/practice"]',
        "HomeAram": '[data-do="mode/shard"]',
        "HomeBotPractice": '[data-do="mode/bots"]',
        "HomeRanked": '[data-do="mode/ranked"]',
        "HomeCasual": '[data-do="mode/casual"]',
    }),
    (GROUPS["Heroes & appearance"]["picker"], "team/practice_picker", {
        "PracticePickerRoot": ".hero-view", "PracticeRoster": ".roster",
        "PracticeStage": ".hero-pane", "PracticePreview": ".preview-figure",
        "PracticeHeroName": ".hero-line h2", "PracticeHeroRole": ".role",
    }),
    ("favorite", "team/practice_picker", {"SaveFavorite": ".save-star"}),
    ("offline-hero-picker shard-picker hero-select hud-entry hero-select-rejection", "team/practice_picker", {"FindMatchButton": ".start-play"}),
    ("collection", "frontend/collection", {
        "CollectionBack": ".row-title .hit", "CollectionGrid": ".roster",
        "AvatarDetailPanel": ".hero-pane",
    }),
    (GROUPS["Heroes & appearance"]["appearance"], "frontend/collection", {
        "CollectionAll": '.filters [data-do="go/collection"]',
        "CollectionWeapons": '.filters [data-do="go/weapons"]',
        "CollectionFace": '.filters [data-do="go/face"]',
        "CollectionIncluded": '.filters [data-do="go/collection-included"]',
        "CollectionStudio": '.filters [data-do="go/avatar-studio"]',
    }),
    (GROUPS["Results & career"]["career"], "career", {
        "CareerProfileTab": '.tabs [data-do="go/career-profile"]',
        "CareerHistoryTab": '.tabs [data-do="go/career-history"]',
        "CareerFriendsTab": '.tabs [data-do="go/career-friends-list"]',
    }),
    ("career-profile career-history career-friends-list career-friends-code", "career", {
        "CareerPanel": ".frame", "CareerBody": ".pane", "CareerClose": 'header [data-do="back"]',
        "CareerLastResultButton": 'header [data-do="go/career-result"]',
    }),
    ("career-history", "career", {"CareerHistoryRetry": '[data-do="refreshCareer"]'}),
    ("career-friends-list career-friends-code", "career", {"CareerFriendsRefresh": '[data-do="refreshCareer"]'}),
    ("career-friends-code", "career", {
        "CareerFriendCodeField": 'input.field', "CareerLookupProfile": '[data-do="lookupFriend"]',
    }),
    ("career-profile", "career", {
        "CareerIdentity": ".player-card",
    }),
    ("game-menu offline-game-menu match-menu", "pause_menu", {
        "PauseMenuPanel": ".game-panel", "SettingsButton": '.game-panel [data-do="go/settings-sound"]',
        "PauseMenuResumeButton": ".game-panel .actions:last-child .strong",
    }),
    (GROUPS["Menu & controls"]["settings"], "pause_menu", {
        "BackButton": '.frame > header [data-do="back"]',
        "PauseMenuCloseButton": '.frame > header .trail .hit',
        "PauseMenuSettingsControlsButton": '.rail [data-do="go/home-help"]',
        "SettingsTabSound": '.rail [data-do="go/settings-sound"]',
        "SettingsTabGraphics": '.rail [data-do="go/settings-graphics"]',
        "SettingsTabCamera": '.rail [data-do="go/settings-camera"]',
        "SettingsTabHud": '.rail [data-do="go/settings-hud"]',
        "SettingsTabLanguage": '.rail [data-do="go/settings-language"]',
        "SettingsTabAbout": '.rail [data-do="go/settings-about"]',
        "PauseMenuSettingsSection": ".settings-pane .surface",
    }),
    ("profile-card", "frontend/card", {"CardBack": ".frame > header .hit"}),
    (GROUPS["Party & queue"]["party"], "frontend/lobby", {
        "LobbyBack": ".frame > header .hit", "LobbySocialScroll": ".people .scroll",
    }),
    ("boot", "frontend/boot", {"BootSplash": ".splash", "BootTitle": ".splash h1"}),
    ("region legal legal-doc region-restart", "legal", {
        "LegalCardPanel": ".sheet", "LegalCardTitle": ".sheet header h2",
    }),
    ("legal", "legal", {"LegalAccept": '.sheet [data-do="go/home"]'}),
    ("server-entry", "mobile_ui", {
        "ConnectionLobbyField": ".sheet input", "ConnectionUse": ".sheet .actions .strong",
    }),
    ("ekza-account", "frontend/collection", {"CollectionConnectAccount": ".sheet"}),
    ("wallet", "frontend/collection", {"CollectionConnectWallet": ".sheet"}),
    (GROUPS["Heroes & appearance"]["aura"], "supporter", {"SupporterClose": ".frame > header .hit"}),
    ("draft-avatars draft-weapons draft-locked draft-error", "frontend/draft", {
        "DraftCancel": ".frame > header .hit",
    }),
    ("prematch-countdown loading-teams party-stage-countdown party-stage-loading", "frontend/loading", {
        "LoadingPhaseTitle": ".frame > header h1", "LoadingRoster": ".load-teams",
        "LoadingReadyCount": ".loading-summary b",
    }),
    ("skill-description", "mobile_controls", {"MobileSkillDescription": ".skill-card"}),
    ("respawn-defeat", "player/respawn_ui", {"RespawnCountdown": ".sheet h2"}),
    ("reaction-bubble", "social", {"SocialReactionBubble": ".bubble"}),
    ("reaction-wheel", "social", {"SocialWheelCancel": ".wheel .hit"}),
    ("reconnect", "net/recovery_ui", {
        "MatchRecoveryControls": ".sheet", "RecoveryHome": '.sheet [data-do="go/resume-match"]',
    }),
    ("sculpture", "sponsorship/info", {"SculptureInfo": ".sheet", "SculptureInfoClose": ".sheet .hit"}),
    ("vote-remake vote-surrender", "pause_menu/match_votes/prompt", {
        "MatchVotePrompt": ".sheet", "MatchVotePromptYes": ".sheet .strong",
        "MatchVotePromptNo": '.sheet .actions [data-do="go/hud"]',
    }),
    ("offline-practice-controls debug-tools", "debug/tools_page", {
        "PauseMenuPracticeBackButton": ".frame > header .hit",
    }),
    ("debug-console", "debug/console", {"DebugConsole": ".terminal"}),
    ("debug-hud", "render_settings", {"MeasuredFps": ".diagnostics"}),
    ("combat-test", "sandbox/ui", {"CombatTestPanel": ".pane", "CombatTestClose": ".frame > header .hit"}),
    ("draft party-stage-draft ranked-draft", "frontend/draft", {
        "DraftLock": '[data-do="go/draft-locked"]', "DraftCancel": ".frame > header .hit",
    }),
    ("searching searching-real", "frontend/searching", {"SearchingCancel": '.actions [data-do="go/home"]'}),
    ("loading-shell loading-failed", "frontend/loading", {
        "LoadingTipArea": ".loading-tip", "LoadingTipText": ".loading-tip span",
    }),
    ("home-help hud-help", "help_overlay", {"HelpDismissButton": ".actions .strong"}),
    (GROUPS["On the field"]["battle"], "edge_hud", {"MatchScoreButton": ".score-ribbon"}),
    ("hud offline-practice shard-hud hud-lane-fight", "mobile_controls", {
        "MobileJoystick": ".joystick", "MobileAttack": ".attack", "MobileRecall": ".recall",
        "MobileHaste": ".haste", "MobileDash": ".dash",
        "MobileMinionAttack": ".minion-btn", "MobileTowerAttack": ".tower-btn",
        **{f"MobileAbility-{i}": f".cast.c{i}" for i in range(4)},
    }),
    ("hud offline-practice shard-hud", "shop", {"GoldShopButton": ".hud-map .choice"}),
    ("shop shop-purchase shop-away", "shop", {
        "ShopCloseButton": ".frame > header .hit", "ShopCards": ".products",
        "ShopEquipment": ".inventory", "ShopBalance": ".inventory h2", "ShopInventory": ".bag",
    }),
    ("scoreboard phone-target-scoreboard shard-score", "edge_hud", {
        "ScoreboardInfoButton": '[data-do="modal/gold"]',
        "ScoreboardCloseButton": '[data-do="closeScore"]',
        "ScoreboardGreenRows": ".team.green", "ScoreboardBlueRows": ".team.blue",
    }),
    ("chat offline-local-chat", "social", {"SocialPhoneComposer": ".comms"}),
    ("result defeat post-match post-match-real interrupted", "frontend/postmatch", {
        "PostMatchBackToMenu": '[data-do="go/home"]',
    }),
]

# Add a short verification record after comparing a native build with the HTML.
# Example format per screen ID: build, viewport, evidence path and remaining differences.
TOUCH_BUILD = "Bevy 0.50.0 Terrace · macOS touch 791×360 EN · "
PARITY = {
    "home": TOUCH_BUILD + "home.png · Warrior. Mode sheet and settings close to the same Home. Offline status in this capture. Warrior turn checked separately at 1352×878 EN on macOS.",
    "mode-select": TOUCH_BUILD + "mode-select.png · Close returns to the same mode picker. Connectivity and market determine available modes.",
    "favorite": TOUCH_BUILD + "favorite.png · Mage. Both densities, last row, filter and ability tooltip checked. Warrior turn and skill rail checked separately at 1352×878 EN on macOS.",
    "offline-hero-picker": TOUCH_BUILD + "offline-hero-picker.png · The practice action replaces the star.",
    "hud": "Bevy 0.50.0 Terrace · Android 2374×1080 EN · hud.png · Local practice, live terrain and combat controls. The HTML scene uses sample actors.",
    "offline-practice": TOUCH_BUILD + "offline-practice.png · Local 5v5. The lane, targets and data are live.",
    "scoreboard": TOUCH_BUILD + "scoreboard.png · Both teams fit with Info open and closed.",
    "profile-card": TOUCH_BUILD + "profile-card.png · Header stays up while the hero, accent and title controls scroll.",
    "collection-included": TOUCH_BUILD + "collection-included.png · The shipped library uses the selected model and a separate card action.",
    "weapons": TOUCH_BUILD + "weapons.png · Offline preview. Studio needs a connected account for the owned list.",
    "face": TOUCH_BUILD + "face.png · The face picker and import controls use the same tab row. No file was selected.",
    "avatar-studio": TOUCH_BUILD + "avatar-studio.png · Offline Studio controls. The HTML uses an example catalogue.",
    "home-help": TOUCH_BUILD + "home-help.png · First-match guide with a fixed dismissal control.",
    "home-help-closed": TOUCH_BUILD + "home-help-closed.png · Returned to Home.",
    "game-menu": TOUCH_BUILD + "game-menu.png · Back from Settings. The compact Home menu has Settings, Controls guide and Back.",
    "match-menu": TOUCH_BUILD + "match-menu.png · Match controls and a simulated remake option.",
    "settings-sound": TOUCH_BUILD + "settings-sound.png · Home opens Settings directly. Back shows Game menu and Close returns to Home.",
    "settings-graphics": TOUCH_BUILD + "settings-graphics.png · Scrolled to model scale and graphics reset.",
    "settings-language": TOUCH_BUILD + "settings-language.png · English selected. About depends on the market.",
    "offline-local-chat": TOUCH_BUILD + "offline-local-chat.png · Local composer with the keyboard hidden. No messages sent.",
    "party-lobby": TOUCH_BUILD + "party-lobby.png · Solo party, disconnected. Presence updates and leadership changes use simulated data in tests.",
    "searching": TOUCH_BUILD + "searching.png · Offline request. The queue and player data vary.",
    "post-match": TOUCH_BUILD + "post-match.png · Local practice without recorded statistics.",
    "vote-remake": TOUCH_BUILD + "vote-remake.png · Synthetic in-match prompt with both voting actions.",
    "shard-picker": TOUCH_BUILD + "shard-picker.png · The same gallery starts local 3v3.",
    "shard-score": TOUCH_BUILD + "shard-score.png · Three 44-unit rows per team. Live HUD behind the score.",
    "collection": TOUCH_BUILD + "collection.png · Eight entries fit. Studio, Face and Weapons have separate tabs.",
    "shard-hud": TOUCH_BUILD + "shard-hud.png · Local match with six players and bridge controls.",
    "shop": TOUCH_BUILD + "shop.png · Wallet and inventory stay in view alongside a scrolling product list.",
    "offline-game-menu": TOUCH_BUILD + "offline-game-menu.png · Shortcuts, career, leave and resume fit. Tools depend on permissions.",
    "settings-hud": TOUCH_BUILD + "settings-hud.png · Active HUD tab. Close and Back sit outside scrolling options.",
    "settings-camera": TOUCH_BUILD + "settings-camera.png · Classic camera. The reset is specific to this group.",
    "debug-tools": TOUCH_BUILD + "debug-tools.png · Local practice with permission. Back stays below the scrolling body.",
    "party-stage-five": TOUCH_BUILD + "party-stage-five.png · Fixture with five members and long names. Leader and action fit.",
    "party-stage-draft": TOUCH_BUILD + "party-stage-draft.png · Fixture with long names. Roles remain beside the team.",
    "ranked-draft": TOUCH_BUILD + "ranked-draft.png · Fixture with two team lists and a four-column roster.",
    "searching-real": TOUCH_BUILD + "searching-real.png · Fixture with 6 of 10 ready. Both decisions are visible.",
    "loading-failed": TOUCH_BUILD + "loading-failed.png · Offline connection failure with retry, cancel and tips.",
    "result": TOUCH_BUILD + "result.png · Fixture with a surrender victory, totals, XP and replay.",
    "vote-surrender": TOUCH_BUILD + "vote-surrender.png · Fixture with a vote in progress. Both answers share a row.",
    "career-profile": TOUCH_BUILD + "career-profile.png · Synthetic player identity, career and account actions side by side.",
    "career-history": TOUCH_BUILD + "career-history.png · Fixture with outcomes, colored markers and details. A separate Android recording checks both edges during Refresh and tab changes.",
    "career-result": TOUCH_BUILD + "career-result.png · Fixture with a saved result and fixed replay controls.",
    "career-result-bottom": TOUCH_BUILD + "career-result-bottom.png · Fixture at the end of the result list.",
    "career-protect": TOUCH_BUILD + "career-protect.png · Fixture with status before instructions. No recovery action taken.",
    "career-devices": TOUCH_BUILD + "career-devices.png · Fixture with linked installations. Read-only capture.",
    "career-friends-code": TOUCH_BUILD + "career-friends-code.png · Simulated player tags. The English Android preview at 2374 × 1080 also showed the field and both actions in full before scrolling.",
    "career-friends-list": TOUCH_BUILD + "career-friends-list.png · Fixture with friends scrolled into view. A separate Android recording checks the backdrop during Refresh and the return to Profile.",
    "career-friend-profile": TOUCH_BUILD + "career-friend-profile.png · Fixture with a sample friend profile.",
    "career-website": TOUCH_BUILD + "career-website.png · Fixture of the account link page. No sign-in attempted.",
    "hero-select": TOUCH_BUILD + "hero-select.png · Practice picker with the default Warrior and all role filters.",
    "draft": TOUCH_BUILD + "draft.png · Loopback practice. Warrior and Jungle selected before locking in.",
    "prematch-countdown": TOUCH_BUILD + "prematch-countdown.png · Loopback practice. All ten players fit above the countdown status.",
    "loading-teams": TOUCH_BUILD + "loading-teams.png · Loopback practice. Both fifth players remain above the readiness indicator.",
    "in-match-first": TOUCH_BUILD + "in-match-first.png · Loopback practice. A short hint points to the controls guide in the game menu.",
}


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def require(ok, message):
    if not ok:
        raise ValueError(message)


def screen_index():
    native = read(ROOT / "scripts/ui_screen_map.json")
    entries = {}
    for kind in ("screens", "gaps"):
        for row in native[kind]:
            key = row["id"]
            require(key not in entries, f"Duplicate native ID {key}")
            entries[key] = {k: row[k] for k in ("title", "source", "run", "frame", "profiles", "route", "app_screen") if k in row}
            entries[key]["kind"] = "Mapped" if kind == "screens" else "Gap"
    for key, (title, module) in EXTRAS.items():
        require(key not in entries, f"{key} is now mapped. Remove its extra entry.")
        entries[key] = dict(title=title, source=f"client/src/{module}.rs", kind="Additional")

    screens = {}
    for group, views in GROUPS.items():
        for view, keys in views.items():
            for key in keys.split():
                require(key in entries and key not in screens, f"Unknown or duplicate view {key}")
                entry = entries[key]
                require((ROOT / entry["source"]).is_file(), f"Missing Rust source for {key}")
                entry["title"] = TITLES.get(key, entry["title"])
                screens[key] = dict(group=group, view=view, task=TASKS[view], **entry)
    require(entries.keys() == screens.keys(), f"Missing HTML views {entries.keys() - screens.keys()}")
    for (module, enum), routes in ENUMS.items():
        source = (SOURCE / f"{module}.rs").read_text()
        body = re.search(rf"enum\s+{enum}\s*{{([^}}]*)}}", source)
        require(body, f"Cannot find {enum} in {module}")
        variants = set(re.findall(r"^\s*(\w+)\s*,", body.group(1), re.M))
        require(variants == routes.keys(), f"Review {enum} variants {variants ^ routes.keys()}")
        for name, key in routes.items():
            require(key in screens, f"{enum}::{name} has no HTML route")
            screens[key].setdefault("bindings", []).append(f"{enum}::{name}")
    for keys, module, controls in CONTROLS:
        path = f"client/src/{module}.rs"
        source = (ROOT / path).read_text()
        for key in keys.split():
            for name, selector in controls.items():
                literal = "MobileAbility-{slot}" if re.fullmatch(r"MobileAbility-[0-3]", name) else name
                require(f'"{literal}"' in source, f"Review {name} in {path} for #{key}")
                screens[key].setdefault("controls", {})[name] = [selector, path]
    for key, record in PARITY.items():
        require(key in screens and record.strip(), f"Missing comparison details for {key}")
        screens[key]["parity"] = record
    for key, entry in screens.items():
        require(entry.get("controls"), f"Map at least one native control or visual anchor for #{key}")
        entry.setdefault("parity", "Terrace · Shared styling. This state has no separate visual comparison yet.")
    return screens


def flow_index(screens):
    """Each step names the expected route followed by the local buttons to get there."""
    flows = read(HERE / "flows.json")
    for name, flow in flows.items():
        require(re.fullmatch(r"[a-z0-9-]+", name), f"Invalid flow ID {name}")
        steps = flow["steps"]
        require(flow["title"].strip() and len(steps) >= 2, f"Incomplete flow {name}")
        for i, step in enumerate(steps):
            where = f"{name} step {i + 1}"
            require(isinstance(step, list) and step and step[0] in screens,
                    f"Unknown route in {where}")
            require((len(step) == 1) == (i == 0), f"Check the button sequence in {where}")
            for action in step[1:]:
                require(isinstance(action, str) and action.strip(), f"Empty action in {where}")
                if action.startswith("go/"):
                    require(action[3:] in screens, f"Unknown destination {action} in {where}")
        for step in flow.get("labels", {}):
            require(step.isdigit() and 1 <= int(step) <= len(steps),
                    f"Invalid label in {name} step {step}")
    return flows


def renderer_locations():
    locations = {}
    for filename in ("concept.js", "panels.js", "match.js"):
        for number, line in enumerate((HERE / filename).read_text().splitlines(), 1):
            match = re.match(r"function (\w+)\(", line)
            if match:
                name = match[1]
                locations[name] = f"{filename}:{number} {name}()"
    return locations


def find_screens(query, screens, flows):
    """Show only relevant routes and the clicks into and out of each example."""
    query = query.strip().casefold()
    exact = query.startswith("#")
    matches = []
    locations = renderer_locations()
    for key, item in screens.items():
        fields = [key, item["title"], item["source"], item["group"], *item.get("bindings", []),
                  *item.get("controls", {})]
        found = key == query[1:] if exact else any(query in v.casefold() for v in fields)
        if found:
            matches.append(key)
            print(f'#{key}  {item["group"]} / {item["title"]}  [{item["kind"]}]')
            renderer = "wardrobe" if item["view"] == "appearance" else item["view"]
            location = locations.get(renderer, f"mirror.js renderers.{item['view']}")
            print(f'  {item["source"]}  |  {location}  |  TODO {item["task"]}')
            if item.get("route"):
                print("  Native path  " + item["route"])
            for name, (selector, module) in item.get("controls", {}).items():
                print(f"  {name}  {selector}  {module}")
    require(matches, f"No screen matches {query!r}")
    for name, flow in flows.items():
        steps = flow["steps"]
        links = [f"#flow/{name}/{n}" for n, step in enumerate(steps, 1) if step[0] in matches]
        if links:
            path = " → ".join(" / ".join(s[1:] + ["#" + s[0]]) for s in steps)
            print(f'{flow["title"]}  {"  ".join(links)}\n  {path}')


def catalog():
    copy = read(HERE / "copy.json")
    data = ROOT / "shared/assets/catalog"
    classes = read(data / "heroes.json")["classes"]
    sheets = read(ROOT / "client/assets/ui/skills/manifest.json")["atlases"]
    names = read(ROOT / "client/i18n/en/hero.json")
    abilities = read(ROOT / "client/i18n/en/ability.json")
    kits = {s["id"]: s["mana_cost"] for s in read(data / "skills.json")["skills"]}
    heroes = {}
    for hero in classes:
        key = hero["id"]
        for prefix in ("m", "p"):
            require((HERE / f"art/{prefix}_{key}.webp").is_file(), f"Add artwork for {key}")
        sheet = next(a for a in sheets if key in a["classes"])
        skills = hero.get("skills") or [a["id"] for a in hero["abilities"]]
        costs = {a["id"]: a["mana_cost"] for a in hero.get("abilities", [])} or kits
        heroes[key] = dict(
            mana=[costs[skill] for skill in skills],
            role=hero["role"], name=names[f"hero.{key}.name"], summary=copy["summaries"][key],
            atlas=sheets.index(sheet), row=sheet["classes"].index(key), rows=sheet["rows"],
            skills=[[abilities[f"ability.{skill}.name"], abilities[f"ability.{skill}.desc"]]
                    for skill in skills],
        )
    items = [{k: item[k] for k in ("id", "name", "cost", "description")}
             for item in read(data / "items.json")["items"]]
    return dict(heroes=heroes, looks=copy["looks"], items=items)


def sync_palette(write):
    """The same local overrides are merged by client/build.rs."""
    folder = ROOT / "client/ui/tokens"
    base = read(folder / "verdant-crown.json")
    palette = read(folder / "terrace.json")
    lines = ["/* Updated by sync.py --write from the client palette. */", "#game {"]
    for key, value in palette.items():
        require(key.startswith("color.") and key in base, f"Unknown palette key {key}")
        require(re.fullmatch(r"#[0-9A-F]{8}", value), f"Invalid sRGB color for {key}")
        name = key[6:].replace(".", "-").replace("_", "-")
        lines.append(f"  --tc-{name}: {value};")
    lines.append("}")
    path = HERE / "palette.css"
    generated = "\n".join(lines) + "\n"
    if write:
        path.write_text(generated, encoding="utf-8")
    require(path.is_file() and path.read_text() == generated, "Palette drift. Run sync.py --write")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="Refresh checked-in browser data")
    parser.add_argument("--find", metavar="QUERY", help="Look up a screen, #id, Rust path or UI node")
    args = parser.parse_args()
    screens = screen_index()
    flows = flow_index(screens)
    if args.find is not None:
        find_screens(args.find, screens, flows)
        if not args.write:
            return
    data = catalog()
    sync_palette(args.write)
    for name, value in [("screens", screens), ("catalog", data)]:
        target = HERE / f"{name}.js"
        rows = [f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}" for k, v in value.items()]
        content = "// Updated by sync.py --write. Edit the source data first.\n"
        if name == "catalog":
            content += "const catalog = " + json.dumps(value, indent=2, ensure_ascii=False) + ";\n"
        else:
            content += "const screens = {\n" + ",\n".join(rows) + "\n};\n"
            paths = [f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}" for k, v in flows.items()]
            content += "const flows = {\n" + ",\n".join(paths) + "\n};\n"
        if args.write:
            target.write_text(content, encoding="utf-8")
        require(target.is_file() and target.read_text() == content,
                f"{target.name} is stale. Run python3 prototypes/ui-mirror/sync.py --write")
    print(f"UI mirror: {len(screens)} views, {len(flows)} flows, {len(ENUMS)} Rust enums, "
          f"{len(data['heroes'])} heroes, {len(data['items'])} items")


if __name__ == "__main__":
    try:
        main()
    except (KeyError, ValueError, OSError) as error:
        sys.exit(str(error))
