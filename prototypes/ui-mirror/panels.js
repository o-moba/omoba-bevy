// Reusable controls and screens for the shell, profile and settings.
Object.assign(paths, {
  settings: "M4 6h6m4 0h6M4 12h11m4 0h1M4 18h2m4 0h10M10 4h4v4h-4zM15 10h4v4h-4zM6 16h4v4H6z",
  globe: "M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0M2 12h20M12 2q-9 10 0 20M12 2q9 10 0 20",
  code: "M7 6l-5 6 5 6M17 6l5 6-5 6M14 4l-4 16",
  sound: "M3 9h4l5-5v16l-5-5H3zM16 8q4 4 0 8M19 5q7 7 0 14",
  display: "M3 4h18v13H3zM12 17v4M7 21h10",
  camera: "M3 7h5l2-3h4l2 3h5v13H3zM8 13a4 4 0 1 0 8 0a4 4 0 1 0-8 0",
  menu: "M3 5h18M3 12h18M3 19h18",
  chat: "M3 4h18v13H10l-5 4v-4H3Z",
  target: "M4 12a8 8 0 1 0 16 0 8 8 0 0 0-16 0m8-10v5m0 10v5M2 12h5m10 0h5",
  attack: "M3 3l4 1 13 13-3 3L4 7ZM21 3l-4 1-5 5m-3 3-5 5 3 3 5-5m3-3 5-5Zm0 11-7 7M3 14l7 7",
  bag: "M4 8h16l1 13H3ZM8 9V6a4 4 0 1 1 8 0v3",
});
const esc = (s) =>
  String(s)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
const actionButton = (action, label, primary = false) =>
  btn(action, label, label, "choice" + (primary ? " strong" : ""));
const link = (id, label, primary = false) => actionButton("go/" + id, label, primary);
const actions = (...buttons) => `<div class="actions">${buttons.join("")}</div>`;
const portrait = (id, size = 38) =>
  `<img class="portrait" alt="${heroes[id].name}" width="${size}" height="${size}" src="${assets["p_" + id]}">`;
const figure = (id, cls = "model") =>
  `<img class="${cls}" src="${assets["m_" + id]}" alt="${heroes[id].name}">`;
const stat = (v, k) => `<div class="metric"><b>${v}</b><small>${k}</small></div>`;
const progress = (n) => `<div class="meter"><i style="width:${n}%"></i></div>`;
const badge = (title) => `<div class="kicker">${title}</div>`;
const listItem = (id, label, value = "", pic = "") =>
  btn("go/" + id, label, `${pic}<strong>${label}</strong><span>${value}</span>${icon("next")}`, "entry");
function tabs(items, cls = "tabs", selected = state.page) {
  return `<nav class="${cls}">${Object.entries(items)
    .map(([id, label]) =>
      btn(
        "go/" + id,
        label,
        label,
        selected === id ? "active" : "",
        `aria-pressed="${selected === id}"`,
      ),
    )
    .join("")}</nav>`;
}
function frame(title, content, tag = "", extra = "", back = "back") {
  panelFrame(`${hit(back, "back", "Back")}<h1>${title}</h1><div class="trail">${tag}</div>`, content, extra);
}
function panelFrame(header, content, extra) {
  if (!game.firstElementChild)
    game.innerHTML = '<div><div class="art"></div><section class="frame"></section></div>';
  const scene = game.firstElementChild;
  scene.className = "scene vista " + extra;
  scene.querySelector(".frame").innerHTML =
    `<header>${header}</header><div class="pane">${content}</div>`;
}
function split(left, right, cls = "") {
  return `<div class="split ${cls}"><div class="surface">${left}</div><div class="surface">${right}</div></div>`;
}
function message(title, body, controls, close = "back") {
  game.insertAdjacentHTML(
    "beforeend",
    `<div class="veil"><section class="sheet appear" role="dialog" aria-label="${title}"><header><h2>${title}</h2>${close ? hit(close, "x", "Close") : ""}</header><div>${body}</div>${actions(controls)}</section></div>`,
  );
}
function start() {
  const id = state.page;
  if (id === "boot") {
    game.innerHTML = `<div class="scene vista"><div class="art"></div><div class="splash">${badge("The Verdant Arena")}<h1>OMOBA</h1>${progress(78)}<p>Loading the world… 78%</p>${link("region", "Continue", true)}</div></div>`;
    return;
  }
  const details = {
    region: [
      "Your account region",
      "Each region keeps its own friends, account and progress. The server follows the region you choose.",
      link("legal", "International", true) + link("region-restart", "Russia"),
    ],
    "region-restart": [
      "Switch accounts?",
      "Restart to open the other region. Your current profile stays in its original region.",
      link("region", "Keep current account") + link("legal", "Restart preview", true),
    ],
    legal: [
      "Before you play",
      "English · International<br>Review the agreement and privacy policy before continuing. This preview records no consent.",
      link("legal-doc", "Review documents") + link("home", "Continue", true),
    ],
    "legal-doc": [
      "Documents",
      "Links open the release documents in the game. This design sample keeps all navigation local.",
      link("legal", "Back") +
        actionButton("note/Agreement link preview", "Agreement") +
        actionButton("note/Privacy link preview", "Privacy policy"),
    ],
  };
  game.innerHTML = '<div class="scene vista"><div class="art"></div></div>';
  message(...details[id], null);
}
function homeNotice(id) {
  const slots = {
    "lobby-news": [
      "News",
      "Regional maintenance is scheduled after the current round.",
      link("home", "Dismiss"),
    ],
    invitation: [
      "Zephyr invites you to a party",
      "",
      link("party-stage-three", "Accept", true) + link("home", "Decline"),
    ],
    "update-available": [
      "Update available · v0.51.0",
      "",
      actionButton("note/Store destination preview", "Download", true) + link("home", "Later"),
    ],
    "protection-prompt": [
      "Save a recovery code to protect your progress.",
      "",
      link("career-protect", "Protect", true) + link("home", "Not now"),
    ],
    "update-required": ["Update required", "Choose a local mode to practise offline, or update to play online.", ""],
    "connection-states": ["Connection lost", "You can still play offline.", link("home", "Retry")],
  };
  const play = game.querySelector(".play");
  if (id === "resume-match") {
    play.innerHTML = btn("go/reconnect", "Resume match", icon("play") + "Resume match", "primary");
    return;
  }
  const [title, detail, controls] = slots[id];
  const scene = game.querySelector(".home");
  scene.classList.add("has-notice");
  scene.insertAdjacentHTML("beforeend", `<aside class="home-notice">
    <strong>${title}</strong>${detail ? `<span>${detail}</span>` : ""}
    ${controls ? actions(controls) : ""}
  </aside>`);
  if (id === "update-required")
    play.querySelector(".primary").outerHTML = btn(
      "note/Store destination preview", "Download update", "Download update", "primary",
    );
}
function notice() {
  const id = state.page;
  const inMatch = ["reconnect", "sculpture", "vote-remake", "vote-surrender"].includes(id);
  if (inMatch) battle();
  else home();
  if (!inMatch && id !== "server-entry") return homeNotice(id);
  const vote = id === "vote-remake";
  const details = {
    "server-entry": [
      "Server address",
      '<label>Server<input class="field" type="text" autocomplete="off" value="localhost" aria-label="Example server"></label>',
      link("home", "Cancel") + link("home", "Use preview", true),
    ],
    reconnect: [
      "Reconnecting…",
      `Recovering your match · Attempt 2 of 5${progress(42)}`,
      link("resume-match", "Home") + link("hud", "Resume", true),
    ],
    sculpture: [
      "Community sculpture",
      "A landmark contributed by the community. This sample has no external destination.",
      link("hud", "Return to match", true),
    ],
  };
  const current = details[id] || [
    vote ? "Remake this match?" : "Surrender?",
    `${vote ? "A teammate failed to connect." : "End the match with a defeat."}  2 yes · 1 no · 18s left${progress(60)}`,
    link("hud", "Vote no") + link(vote ? "interrupted" : "defeat", "Vote yes", true),
  ];
  message(...current, inMatch ? "go/hud" : "go/home");
}
function guide() {
  const field = state.page === "hud-help";
  const steps = [
    ["Move", "Drag the left stick to follow your minions."],
    ["Attack", "Hold Attack to repeat. Drag to lock a target."],
    ["Abilities", "Tap to cast or hold to read a skill."],
    ["Grow", "Defeat minions for gold. Buy at your base."],
    ["Recover", "Recall to your sanctuary to heal."],
    ["Win", "Clear a lane, then destroy the enemy base."],
  ];
  frame(
    field ? "Combat guide" : "Field guide",
    `<div class="lessons">${steps.map(([name, text], i) => `<div class="surface">${badge("0" + (i + 1) + emblem(["star","sword","dash","coin","recall","arena"][i]))}<h3>${name}</h3><p>${text}</p></div>`).join("")}</div>${actions(link(field ? state.hud : state.helpOrigin, field ? "Got it · Play" : state.helpOrigin === "home-help-closed" ? "Back to home" : "Back to settings", true))}`,
    field ? "Practice guide" : "Verdant Arena",
  );
}
const appearanceTabs = () =>
  tabs(
    {
      collection: "All",
      weapons: "Weapons",
      face: "Face",
      "collection-included": "Included",
      "avatar-studio": "Studio",
    },
    "filters",
  );
function wardrobe() {
  const id = state.page;
  if (id === "collection") return appearance();
  const studio = id === "avatar-studio",
    included = id === "collection-included",
    motion = id === "avatar-motion",
    face = id === "face";
  let left, right;
  if (studio || included) {
    const roster = included ? Object.keys(heroes) : looks.map((l) => l.slug);
    left = `<div class="mini-grid">${roster
      .map((key, i) => {
        const name = included ? heroes[key].name : looks[i].name;
        return btn(
          included ? "inspect/" + key : "sample/" + i,
          name,
          `<img src="${assets[(included ? "p_" : "a_") + key]}" alt=""><small>${name}</small>`,
          (included ? key === state.hero : i === state.look) ? "active" : "",
        );
      })
      .join("")}</div>`;
    right = studio
      ? `<img class="model" alt="" src="${assets["a_" + looks[state.look].slug]}"><h3>${looks[state.look].name}</h3>${actions(link("ekza-account", "Connect Ekza"), link("avatar-motion", "Preview", true))}`
      : figure(state.hero) +
        `<h3>${heroes[state.hero].name}</h3>` +
        actions(link("weapons", "Weapons"), actionButton("equipHero", "Use hero", true));
  } else {
    const field = motion ? "motion" : face ? "face" : "weapon";
    const choices = motion
      ? ["Idle", "Walk", "Run", "Attack", "Cast", "Hit", "Death", "Jump"]
      : face
        ? ["Profile picture", "Saved image", "Black mask"]
        : ["Class default", "Ember Blade", "Guardian Crest", "Swift Grip"];
    left =
      badge(motion ? "Animation clips" : face ? "Face source" : "Loadout · included") +
      `<div class="option-grid">${choices.map((v) => actionButton(field + "/" + v, v, v === state[field])).join("")}</div>` +
      (face
        ? link("collection", "Choose profile picture")
        : motion
          ? link("collection", "Back to portraits")
          : link("ekza-account", "My Ekza library"));
    right =
      (motion
        ? `<img class="model" alt="" src="${assets["a_" + looks[state.look].slug]}">`
        : figure(state.favorite)) +
      `<h3>${state[field]}</h3><p>${motion ? "Clip selection · still preview" : "Selection preview · model unchanged"}</p>`;
  }
  frame(motion ? "Avatar preview" : "Appearance", split(left, right, "wardrobe"), appearanceTabs());
}
const accents = ["#6bdfbb", "#e9bf7c", "#96c4ff"];
function card() {
  const img =
    state.profile === null ? assets["p_" + state.favorite] : assets["a_" + looks[state.profile].slug];
  frame(
    "Profile card",
    split(
      `<div class="player-card" style="--tone:${accents[state.accent]}"><img src="${img}" alt=""><h2>Northstar</h2>${badge(state.title || "Newcomer")}<p>Level 1 · ${heroes[state.favorite].name}</p></div>`,
      listItem("collection", "Profile portrait", "Change") +
        listItem("favorite", "Main hero", heroes[state.favorite].name) +
        actions(
          ...["Jade", "Gold", "Sky"].map((t, i) => actionButton("accent/" + i, t, i === state.accent)),
        ) +
        actions(
          actionButton("title", "Title · " + (state.title || "Newcomer")),
          link("career-profile", "Done", true),
        ),
    ),
    "Player identity",
  );
}
function account() {
  const wallet = state.page === "wallet";
  game.innerHTML = '<div class="scene vista"><div class="art"></div></div>';
  message(
    wallet ? "Connect wallet" : "Connect Ekza",
    wallet
      ? "Optional for the included roster. Approval is simulated in this preview."
      : "Open the approval page on your device, then return to your library. Sample link code · DEMO ONLY",
    wallet
      ? link("ekza-account", "Back") + link("avatar-studio", "Preview approval", true)
      : link("wallet", "Optional wallet") + link("avatar-studio", "Preview approval", true),
  );
}
function aura() {
  const name = state.page.split("-")[1];
  frame(
    "Hero appearance",
    split(
      `<div class="showcase ${name}">${figure(state.favorite)}</div>`,
      badge("Preview only · locked on this account") +
        `<h2>${name[0].toUpperCase() + name.slice(1)} aura</h2><p>Cosmetic only. Previewing an aura does not change your combat stats.</p>` +
        tabs({
          "supporter-solar": "Solar",
          "supporter-lunar": "Lunar",
          "supporter-verdant": "Verdant",
        }) +
        actions(
          actionButton("aura/" + name, state.aura === name ? "Hide aura" : "Show preview", true),
          link("career-devices", "Devices"),
        ),
      "aura",
    ),
    "Previewing does not unlock a style",
  );
}
const careerTabs = {
  "career-profile": "Profile",
  "career-history": "History",
  "career-friends-list": "Friends",
};
const isCareerTab = (id) => Object.hasOwn(careerTabs, id) || id === "career-friends-code";
function career() {
  const id = state.page;
  const refresh = actionButton("refreshCareer", "Refresh");
  let content,
    title = screens[id].title.replace("Career · ", "");
  if (id === "career-profile") {
    title = "Your profile";
    content = split(
      `<div class="player-card">${portrait(state.favorite, 76)}<h2>Northstar</h2>${badge("Newcomer · #2104")}${actions(stat("1 000", "Rating"), stat("12", "Matches"), stat("7", "Wins"))}${actions(link("profile-card", "Customize card"), link("career-devices", "Account"))}</div>`,
      listItem("career-protect", "Protect progress", "Check now") +
        listItem("career-website", "Website account", "Link") +
        listItem("leaderboard", "Leaderboard", "Bronze") +
        listItem("supporter-solar", "Hero aura", "Preview"),
    );
  } else if (id === "career-result" || id === "career-result-bottom") {
    const bottom = id.endsWith("bottom");
    title = "Match breakdown";
    content = `<div class="breakdown"><div><b>${bottom ? "Blue team" : "Green team"}</b><b>K/D/A</b><b>Hero</b><b>Creeps</b><b>Structures</b><b>Taken</b></div>${match[Number(bottom)].map(([n, h, l, k], i) => `<div><b>${portrait(h, 26)}${n}</b><span>${k}</span>${[1214, 632, 206, 780].map((v) => `<span>${v + i * 97}</span>`).join("")}</div>`).join("")}</div>${actions(link("career-history", "History"), link(bottom ? "career-result" : "career-result-bottom", bottom ? "Green team" : "Blue team", true))}`;
  } else if (["career-history", "leaderboard"].includes(id)) {
    const leaders = id === "leaderboard";
    content = `<div class="surface scroll ${leaders ? "" : "match-history"}">${match[0].map(([n, h], i) => listItem(leaders ? "career-friend-profile" : "career-result", leaders ? i + 1 + "　" + n : (i % 2 ? "Defeat" : "Victory") + "　·　" + heroes[h].name, leaders ? 1400 - i * 50 : "5 vs 5　·　" + (13 + i) + " min　·　" + (i % 2 ? "−12" : "+18") + " rating", portrait(h, 34))).join("")}</div>`;
  } else if (id === "career-friends-code") {
    content = split(
      `<h2>Friends</h2><p>Friends and their status on this server. Refresh to update.</p>
       <p>Player tag · share this with friends</p><h3>Northstar#2104</h3>
       ${link("career-friends-list", "Friends · 3 online")}`,
      `<label>Find a friend by nickname#1234
         <input class="field" aria-label="Player tag" placeholder="Nickname#1234" value="Zephyr#4052">
       </label>
       ${actions(actionButton("lookupFriend", "Find player", true), refresh)}
       <div class="lookup-result" role="status"></div>`,
      "friend-lookup",
    );
  } else if (id === "career-friends-list" || id === "career-friend-profile") {
    const friend = id === "career-friend-profile";
    content = split(
      badge(friend ? "Friend profile" : "Friends · 3 online") +
        `<h2>${friend ? "Zephyr" : "Your team"}</h2><p>${friend ? "Level 12 · Ranger · Silver" : "Invite friends to a party or look up a friend code."}</p>` +
        actions(link("career-friends-code", "Find a friend"), link("party-lobby-members", "Invite", true), friend ? "" : refresh),
      friend
        ? `<div class="player-card">${portrait("ranger", 72)}${actions(stat(1340, "Rating"), stat(42, "Wins"))}${actionButton("friend", state.friend ? "Request sent" : "Add friend", true)}</div>`
        : [
            ["Zephyr", "ranger"],
            ["Bamboo", "cleric"],
            ["Rune", "mage"],
          ]
            .map(([name, h]) => listItem("career-friend-profile", name, "Online", portrait(h)))
            .join(""),
    );
  } else {
    const pages = {
      "career-sign-in": [
        "Sign in",
        "The selected account region determines the available sign-in methods. This preview uses a sample profile.",
        link("career-devices", "Link a device") +
          actionButton("note/Example sign-in only", "Continue in browser", true),
      ],
      "career-website": [
        "Website account",
        "Pair this profile with the player portal. The preview uses a sample request.",
        link("career-devices", "New device") +
          actionButton("note/Portal link ready in preview", "Link website", true),
      ],
      "career-devices": [
        "Link or recover",
        "Compare the fingerprint on both devices. This example cannot sign in or switch an account.",
        link("career-sign-in", "Sign in") + link("recovery-entry", "Recover") +
          actionButton("note/Preview request created", "Start request", true),
      ],
      "career-protect": [
        "Protect progress",
        "Keep access when you change phones. This example shows a profile with no recovery method.",
        link("career-devices", "Devices") + link("recovery-codes", "Create codes", true),
      ],
      "recovery-codes": [
        "Recovery codes",
        "Each code works once. Keep codes private. These samples cannot be used to sign in.",
        link("career-protect", "Done", true),
      ],
      "recovery-entry": [
        "Recover account",
        "Use a saved recovery code, then review the account. Never enter a real code into this preview.",
        link("career-devices", "Cancel") +
          actionButton("note/Example account shown", "Use sample", true),
      ],
    };
    const [head, body, buttons] = pages[id];
    title = head;
    content = split(
      badge(id === "career-protect" ? "Unprotected · sample profile" : "Northstar · sample profile") + `<h2>${head}</h2><p>${body}</p>` + actions(buttons),
      `<div class="player-card">${icon("favorite")}${badge("Preview only")}<h3>${id === "recovery-codes" ? "DEMO •••• 01　　DEMO •••• 02" : id === "recovery-entry" ? "•••• •••• •••• SAMPLE" : "This phone · Android"}</h3>${link("career-profile", "Your profile")}</div>`,
    );
  }
  if (isCareerTab(id)) {
    const selected = id === "career-friends-code" ? "career-friends-list" : id;
    // Like the career QA fixture, this sample account has a saved match.
    const header = tabs(careerTabs, "tabs", selected) + link("career-result", "Last match") +
      (id === "career-history" ? refresh : "") + actionButton("back", "Close");
    panelFrame(header, content, "career-panel");
  } else {
    frame(title[0].toUpperCase() + title.slice(1), content, tabs({ ...careerTabs, "career-devices": "Account" }));
  }
}

const defaults = {
  sound: { Master: 80, Music: 25, Effects: 70, Interface: 60 },
  graphics: { "Main light": 70, Ambient: 50, "Frame rate": 60, "Model scale": 85 },
  camera: { Distance: 60, Pitch: 55, Rotation: 50, "Field of view": 65 },
  hud: { "Joystick X": 30, "Joystick Y": 40, "Skills X": 80, "Skills Y": 40 },
};
function settings() {
  const tab = state.page.slice(9);
  const labels = {
    sound: "Sound",
    graphics: "Graphics",
    camera: "Camera",
    hud: "HUD layout",
    language: "Language",
    about: "About",
  };
  // Keep the scrollable rail mounted while changing sections. Its last
  // entries must remain reachable without moving the fixed Back/Close row.
  if (!game.querySelector(".settings-pane")) {
    const glyphs = { sound: "sound", graphics: "display", camera: "camera", hud: "target", language: "globe", about: "info" };
    const rail = Object.entries(labels).map(([id, label]) =>
      btn("go/settings-" + id, label, icon(glyphs[id]) + label),
    ).join("") + btn("go/home-help", "Controls guide", icon("info") + "Controls guide");
    frame(
      "Settings",
      `<div class="settings-pane"><nav class="rail scroll">${rail}</nav><div class="surface scroll"></div></div>`,
      hit("go/home", "x", "Close settings"),
      "settings-window",
    );
  }
  const close = state.matchMenu === "game-menu" ? "home" : state.hud;
  game.querySelector(".settings-window .trail .hit").dataset.do = "go/" + close;
  for (const button of game.querySelectorAll(".rail [data-do^='go/settings-']")) {
    const active = button.dataset.do === "go/" + state.page;
    button.classList.toggle("active", active);
    button.setAttribute("aria-pressed", String(active));
    if (active) {
      const rail = button.parentElement;
      const top = button.offsetTop - rail.offsetTop;
      rail.scrollTop = Math.max(top + button.offsetHeight - rail.clientHeight, Math.min(top, rail.scrollTop));
    }
  }
  let controls;
  if (defaults[tab]) {
    const toggle = {
      sound: "Mute sound",
      graphics: "Reduce motion",
      camera: "Bridge view",
      hud: "Show FPS counter",
    }[tab];
    controls =
      Object.entries(defaults[tab])
        .map(([id, initial]) => {
          const value = state.settings[id] ?? initial;
          const max = id === "Frame rate" ? 120 : 100;
          const unit = tab === "sound" ? "%" : "";
          return `<label class="setting">${id}<input data-setting="${id}" data-unit="${unit}" type="range"
            min="0" max="${max}" value="${value}" style="--fill:${100 * value / max}%"><output>${value}${unit}</output></label>`;
        })
        .join("") +
      actions(
        actionButton("toggle/" + toggle, toggle + " · " + (state.settings[toggle] ? "On" : "Off")),
        actionButton("restore/" + tab, "Reset"),
        tab === "hud"
          ? actionButton("toggle/Tips", "Tips · " + (state.settings.Tips ? "On" : "Off"))
          : "",
      );
  } else if (tab === "language")
    controls =
      badge("Interface language") +
      `<h2>${state.language || "English"}</h2><p>English design copy remains visible while you try the selector.</p>` +
      actions(
        ...["English", "Chinese", "Russian"].map((l) =>
          actionButton("language/" + l, l, (state.language || "English") === l),
        ),
      );
  else
    controls =
      badge("Open Moba") +
      `<h2>The Verdant Arena</h2><p>Android · 0.50.0 · Terrace preview</p>` +
      listItem("legal-doc", "Agreements & privacy") +
      listItem("region", "Account region", "International");
  const body = game.querySelector(".settings-pane .surface");
  const position = body.dataset.tab === tab ? body.scrollTop : 0;
  body.dataset.tab = tab;
  body.innerHTML = `<h2>${labels[tab]}</h2>${controls}`;
  body.scrollTop = position;
}
document.addEventListener("input", (e) => {
  if (e.target.matches("[data-setting]")) {
    state.settings[e.target.dataset.setting] = +e.target.value;
    e.target.style.setProperty("--fill", (100 * e.target.value / e.target.max) + "%");
    e.target.nextElementSibling.value = e.target.value + e.target.dataset.unit;
  }
});
function menu() {
  const id = state.page;
  const offline = id === "offline-game-menu",
    online = id === "match-menu",
    controls = id === "offline-practice-controls";
  if (controls) {
    frame(
      "Practice controls",
      split(
        badge("Local session") +
          `<h2>${heroes[state.practice].name}</h2><p>Try another hero or change the local training setup.</p>` +
          actions(
            link("offline-hero-picker", "Switch hero"),
            link("offline-reentered-wildspark", "Try Wildspark", true),
          ),
        ["Pause bots", "Unlimited mana", "Instant cooldowns"]
          .map((label) =>
            actionButton("toggle/" + label, label + " · " + (state.settings[label] ? "On" : "Off")),
          )
          .join("") + link("offline-practice", "Resume practice", true),
      ),
      "Offline",
    );
    return;
  }
  const shortcut = (id, title, glyph) =>
    btn("go/" + id, title, icon(glyph) + title, "choice");
  if (!online && !offline) {
    panelFrame(
      `<h1>Game menu</h1><div class="trail">${hit("back", "x", "Close menu")}</div>`,
      `<section class="surface game-panel">
        ${shortcut("settings-sound", "Settings", "settings")}
        ${shortcut("home-help", "Controls guide", "info")}
        ${actions(btn("go/home", "Back", icon("play") + "Back", "choice strong"))}
      </section>`,
      "home-menu",
    );
    return;
  }
  const context = offline ? "Offline practice · No rank or progression rewards." : "Match in progress";
  const matchActions = `
     ${offline ? shortcut("offline-practice-controls","Practice controls","target") : shortcut("vote-surrender","Surrender vote","chat")}
     ${online ? shortcut("vote-remake","Remake match","reset") : shortcut("debug-tools","Debug tools","code")}
     ${actions(link("career-profile","Profile"),link("career-history","History"),link("career-friends-list","Friends"),link("result","Show result"))}`;
  const footer = actions(offline ? link("offline-return-home","Leave practice") : link("resume-match","Leave match"), link(state.hud,"Resume",true));
  frame(
    "Game menu",
    `<section class="surface game-panel">
     <div class="panel-caption">${context}</div>
     ${shortcut("settings-sound","Settings","settings")}
     ${shortcut("hud-help","Controls guide","info")}
     ${matchActions}
     ${footer}
    </section>`,
  );
}
function debug() {
  const id = state.page;
  if (id === "debug-hud") {
    battle();
    game.insertAdjacentHTML(
      "beforeend",
      `<div class="diagnostics">60 FPS<br>16.7 ms · 0 ms RTT<br>Entities 1 248${link("debug-tools", "Hide")}</div>`,
    );
    return;
  }
  const sandbox = id === "combat-test",
    consoleView = id === "debug-console";
  const content = consoleView
    ? `<div class="terminal">&gt; ui.inspect<br>Screen　InMatch<br>Overlay　Debug tools<br>${state.log ? "&gt; stats　60 fps · 16.7 ms" : ""}</div>${actions(actionButton("demoCommand", "Run sample"), link("debug-tools", "Back"))}`
    : sandbox
      ? split(
          figure(state.hero),
          badge("Combat Test") +
            `<h2>${heroes[state.hero].name}</h2>` +
            actions(
              ...["mage", "warrior", "ranger"].map((k) =>
                actionButton("inspect/" + k, heroes[k].name, k === state.hero),
              ),
            ) +
            actions(
              link("target-minion", "Minion"),
              link("target-hero", "Hero"),
              link("target-structure", "Tower"),
            ),
        )
      : split(
          listItem("debug-console", "Debug console") +
            listItem("debug-hud", "Debug HUD") +
            listItem("combat-test", "Combat Test"),
          badge("Local diagnostics") +
            `<h2>Developer tools</h2><p>Sample metrics and commands only. No console access or changes to the client.</p>`,
        );
  frame(
    screens[id].title,
    content,
    "Developer preview",
    "",
    "go/" + (id === "debug-tools" ? "game-menu" : "debug-tools"),
  );
}
function panelAction(key, arg) {
  if (key === "lookupFriend") {
    const tag = game.querySelector(".field").value.trim();
    game.querySelector(".lookup-result").innerHTML = tag.toLowerCase() === "zephyr#4052"
      ? listItem("career-friend-profile", "Zephyr", "View", portrait("ranger"))
      : "No sample player found. Try Zephyr#4052.";
    return true;
  }
  if (key === "refreshCareer") {
    showNotice(state.page === "career-history" ? "Sample history refreshed" : "Sample friends refreshed");
    return true;
  }
  if (
    ["inspect", "sample", "accent", "face", "weapon", "motion", "language", "lane", "channel"].includes(
      key,
    )
  ) {
    const prop = { inspect: "hero", sample: "look" }[key] || key;
    state[prop] = ["look", "accent"].includes(prop) ? +arg : arg;
  } else if (key === "title") state.title = state.title === "Lane Regular" ? "Newcomer" : "Lane Regular";
  else if (key === "friend") state.friend = !state.friend;
  else if (key === "demoCommand") state.log = !state.log;
  else if (key === "toggle") state.settings[arg] = !state.settings[arg];
  else if (key === "restore") {
    for (const name in defaults[arg]) delete state.settings[name];
    state.notice = "Sliders reset";
  } else if (key === "aura") state.aura = state.aura === arg ? "" : arg;
  else if (key === "equipHero") {
    state.favorite = state.hero;
    navigate("home");
    return true;
  } else return false;
  draw();
  return true;
}
