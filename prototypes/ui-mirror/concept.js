// The study keeps all state in memory. No network, storage or game writes.
const $ = (selector) => document.querySelector(selector);
const game = $("#game");
const { heroes, looks } = catalog;

const paths = {
  dense:
    "M3 3h3v3H3zm7.5 0h3v3h-3zM18 3h3v3h-3zM3 10.5h3v3H3zm7.5 0h3v3h-3zm7.5 0h3v3h-3zM3 18h3v3H3zm7.5 0h3v3h-3zm7.5 0h3v3h-3z",
  normal: "M3 3h6.7v6.7H3zm11.3 0H21v6.7h-6.7zM3 14.3h6.7V21H3zm11.3 0H21V21h-6.7z",
  back: "M15 5 8 12l7 7",
  next: "M9 5l7 7-7 7",
  up: "m5 15 7-7 7 7",
  down: "m5 9 7 7 7-7",
  x: "M6 6l12 12M6 18 18 6",
  check: "m5 12 4 4L19 6",
  reset: "M4 5v5h5M4 10a8.5 8.5 0 1 1 .9 6",
  expand: "M4 9V4h5m6 0h5v5m0 6v5h-5M4 15v5h5",
  shrink: "M9 4v5H4m16 0h-5V4m0 16v-5h5M4 15h5v5",
  star: "m12 2 3 6.5 7 .9-5.2 5 .9 7-5.7-3.3-5.7 3.3.9-7L2 9.4l7-.9Z",
  play: "M7 4v16l12-8Z",
  info: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0 M12 11v6m0-10v.2",
  home: "M3 10 12 3l9 7v10H3Z M9 20v-6h6v6",
  favorite: "m12 2 9 7-3 10-6 3-6-3L3 9Z M8 11v2m8-2v2m-6 3h4",
  practice: "M13 3 4 12l8 8 9-9-2-5Z M6 14l-3 3m7 1-3 3m9-14-4 4",
  score: "M4 20v-8h4v8Zm6 0V4h4v16Zm6 0V9h4v11Z",
  collection: "M12 2 22 8 12 14 2 8Z M2 12l10 6 10-6M2 16l10 6 10-6",
  arrow: "M3 12h17m-6-6 6 6-6 6",
  history: "M4 5v5h5M4 10a8.5 8.5 0 1 1 .9 6M12 8v5l3 2",
  friends:
    "M11 8a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0ZM2 20v-2a5.5 4.2 0 0 1 11 0v2 M15 5a3.5 3.5 0 0 1 0 7m2 3c3 0 4 2 4 4v1",
  account: "M16 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M4 21v-2a8 6 0 0 1 16 0v2",
  face: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9 9v1m6-1v1m-7 4q4 5 8 0",
};
function icon(name, filled = false) {
  return `<svg viewBox="0 0 24 24" fill="${filled ? "currentColor" : "none"}" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="${name === "check" ? 2.8 : 1.7}" aria-hidden="true"><path d="${paths[name]}"/></svg>`;
}
const roles = {
  all: "All",
  solo: "Solo",
  jungle: "Jungle",
  mid: "Mid",
  carry: "ADC",
  support: "Support",
};
const initial = () => ({
  page: "favorite",
  overview: false,
  favorite: "warrior",
  pick: "mage",
  practice: "cinderforge",
  filter: "all",
  position: 0,
  skill: null,
  modal: null,
  mode: "practice",
  look: 0,
  profile: null,
  scoreSize: 5,
  returnTo: "home",
  party: [],
  hero: "mage",
  lane: "mid",
  settings: {},
  accent: 0,
  gold: 240,
  bag: [],
  face: "Black mask",
  weapon: "Class default",
  motion: "Idle",
  reaction: "♥",
  channel: "Team",
  messages: [],
  tip: 0,
  notice: "",
  aura: "",
  friend: false,
  online: false,
  hud: "hud",
  partyDraft: false,
  matchMenu: "game-menu",
});
let state = initial();
const btn = (action, label, content, cls = "", ext = "") =>
  `<button data-do="${action}" aria-label="${label}" class="${cls}" ${ext}>${content}</button>`;
const hit = (act, name, label, extra = "") => btn(act, label, icon(name), "hit", extra);
const goBack = () => hit(state.returnTo, "back", "Back");
const showTab = (active) => `class="${active ? "active" : ""}" aria-pressed="${active}"`;
function scale() {
  const k = $("#device").getBoundingClientRect().width / (2374 / 3);
  game.style.transform = `scale(${k})`;
}
new ResizeObserver(scale).observe($("#device"));
function tile(id) {
  const hero = heroes[id],
    selected = state.pick === id,
    favorite = state.favorite === id;
  const star = favorite ? `<i class="tag star">${icon("star", true)}</i>` : "";
  const check = selected ? `<i class="tag check">${icon("check")}</i>` : "";
  return btn(
    "hero/" + id,
    hero.name + (favorite ? ", favorite" : ""),
    `<span class="face"><img alt="" src="${assets["m_" + id]}"></span>${star}${check}<span class="label">${hero.name}</span>`,
    "tile" + (selected ? " selected" : ""),
    `aria-pressed="${selected}"`,
  );
}
// Balance rows so the last hero never sits alone in a wide empty strip.
function arrange(ids, capacity) {
  if (!ids.length) return [];
  const rowCount = Math.ceil(ids.length / capacity);
  const minimum = Math.floor(ids.length / rowCount),
    remainder = ids.length % rowCount;
  let start = 0;
  return Array.from({ length: rowCount }, (_, index) => {
    const stop = start + minimum + Number(index < remainder);
    const row = ids.slice(start, stop);
    start = stop;
    return row;
  });
}
const matches = () =>
  Object.keys(heroes).filter((id) => state.filter === "all" || heroes[id].role === state.filter);
function picker(reveal = false) {
  const list = matches();
  const compact = state.overview && state.filter === "all" && list.length > 6;
  const innerWidth = (parseFloat(getComputedStyle(game).width) - 88 - 12) * 0.62 - 18;
  const columns = compact ? 6 : Math.min(list.length, Math.max(1, Math.floor((innerWidth + 8) / 100)));
  const rows = arrange(list, columns);
  const content = rows
    .map(
      (group) =>
        `<div class="hero-row" style="--count:${group.length}">${group.map(tile).join("")}</div>`,
    )
    .join("");
  const variant = compact ? " overview" : list.length <= columns ? " short" : "";
  const switcher =
    state.filter === "all" && list.length > 6
      ? hit("layout", compact ? "normal" : "dense", compact ? "Large portraits" : "Show all heroes")
      : "";

  const title =
    {
      favorite: "Heroes",
      "offline-hero-picker": "Offline practice",
      "shard-picker": "Shard Causeway",
      "hud-entry": "Join a team",
    }[state.page] || "Choose your hero";
  const tabs = Object.entries(roles)
    .map(
      ([key, label]) =>
        `<button data-do="role/${key}" ${showTab(state.filter === key)}>${key === "all" ? emblem("star") : `<img alt="" src="${assets["role_" + key]}">`}${label}</button>`,
    )
    .join("");
  const index = rows.findIndex((row) => row.includes(state.pick));
  const label =
    index < 0
      ? btn(
          "show",
          "Show " + heroes[state.pick].name,
          `${icon("back")} ${heroes[state.pick].name} hidden · Show all`,
          "return-pick",
        )
      : `<span><i class="legend-star">${icon("star", true)}</i>Favorite</span><span><i class="legend-check">${icon("check")}</i>Selected</span>`;
  game.innerHTML = `<div class="scene hero-view gallery"><div class="art"></div>${motes()}
    <section class="picker">
      <div class="row-title">${goBack()}<h1>${title}</h1><span><b>${list.length}</b> heroes</span>${switcher}</div>
      <div class="filters">${tabs}</div>
      <div class="roster${variant}" style="--count:${columns}" aria-label="Hero list" tabindex="0">${content}</div>
      <div class="roster-bar">${label}
        ${!compact && list.length > columns * 2 ? `<div class="pager">${hit("prev", "up", "Previous heroes")}<span id="range"></span>${hit("more", "down", "More heroes")}</div>` : ""}
      </div>
    </section><section class="hero-pane"></section></div>`;
  const grid = $(".roster");
  grid.scrollTop = compact ? 0 : reveal ? Math.max(0, index - 1) * 96 : state.position;
  const update = () => {
    state.position = grid.scrollTop;
    if (!$("#range")) return;
    const r = Math.round(state.position / 96);
    const start = 1 + rows.slice(0, r).flat().length;
    $("#range").textContent =
      `${start}–${start + rows.slice(r, r + 2).flat().length - 1} / ${list.length}`;
    $(".pager button:first-child").disabled = grid.scrollTop <= 1;
    $(".pager button:last-child").disabled = grid.scrollTop >= grid.scrollHeight - grid.clientHeight - 1;
  };
  grid.onscroll = update;
  update();
  heroPanel();
  if (state.page === "hero-select-rejection")
    message(
      "Could not join",
      "Choose an included hero or check the connected account.",
      link("hero-select", "Try again", true) + link("ekza-account", "Account"),
    );
  if (state.page === "hud-entry")
    game.querySelector(".roster-bar").innerHTML =
      "Your team and starting side are assigned automatically.";
  if (state.page === "hero-select")
    game.querySelector(".roster-bar").innerHTML =
      link("avatar-studio", "Studio avatars") +
      link("ekza-account", "Account") +
      "<span>Play to join</span>";
}
function heroPanel() {
  const id = state.pick,
    h = heroes[id],
    saved = state.favorite === id,
    fav = state.page === "favorite";
  const action =
    (fav
      ? saved
        ? "Current favorite"
        : "Set favorite"
      : ["hero-select", "hud-entry"].includes(state.page)
        ? "Find match"
        : state.mode === "shard"
          ? "Play 3×3"
          : "Start practice") +
    " · " +
    h.name;
  const abilities = h.skills
    .map(([name], i) => {
      const style = `background-image:url('${assets["skills" + h.atlas]}');background-size:400% ${100 * h.rows}%;background-position:${(i / 3) * 100}% ${(100 * h.row) / Math.max(h.rows - 1, 1)}%`;
      return btn(
        "skill/" + i,
        name,
        `<i style="${style}"></i>`,
        "skill" + (i === state.skill ? " active" : ""),
        `aria-pressed="${state.skill === i}"`,
      );
    })
    .join("");
  const tip = h.skills[state.skill];
  $(".hero-pane").innerHTML = `<div class="floor"></div>
    ${stageFigure(id, "preview-figure")}
    <div class="skills">${abilities}</div>
    ${tip ? `<aside class="skill-tip appear"><div class="tip-top">${tip[0]}${hit("hide", "x", "Close ability")}</div>${tip[1]}</aside>` : ""}
    <div class="hero-line"><h2>${h.name}</h2><span class="role"><img alt="" src="${assets["role_" + h.role]}">${roles[h.role]}</span></div>
    <p class="playstyle">${h.summary}</p>
    ${btn("confirm", action, icon(fav ? "star" : "play", !fav || saved), "side-action " + (fav ? "save-star" : "start-play"), 'title="' + action + '"' + (fav && saved ? " disabled" : ""))}`;
}

const match = [
  [
    ["Rune", "mage", 1, "1/0/0", 574],
    ["Zephyr", "ranger", 12, "1/0/0", 10574],
    ["Practice 1", "cinderforge", 6, "0/0/0", 74],
    ["Salt", "warden", 3, "0/0/0", 318],
    ["Bamboo", "cleric", 1, "0/0/0", 74],
  ],
  [
    ["Comet", "chainkeeper", 1, "1/1/0", 574],
    ["Mist", "dawnweaver", 1, "0/1/0", 74],
    ["Amber", "warrior", 11, "0/0/0", 74],
    ["Cobalt", "wildspark", 1, "0/0/1", 74],
    ["Siren", "ranger", 1, "0/0/0", 74],
  ],
];
// The same roster drives the score sheet and the portrait strip. Replace the
// example player with the current pick without duplicating an allied class.
function greenRoster() {
  return match[0].slice(0, state.scoreSize).map(([name, id, ...stats]) => {
    const pick = name === "Practice 1" ? state.practice : id === state.practice ? "cinderforge" : id;
    return [name, pick, ...stats];
  });
}
function scoreRow([nick, id, lvl, kda, gold]) {
  const own = nick === "Practice 1";
  if (own && state.online) nick = "Northstar";
  return `<div class="score-row${own ? " local" : ""}">
    <div class="avatar"><img alt="" src="${assets["p_" + id]}"><span>${lvl}</span></div>
    <div class="player"><strong>${nick}${own ? "<i>You</i>" : ""}</strong><small>${heroes[id].name}${own || state.online ? "" : " · BOT"}</small></div>
    <b>${kda}</b><b class="gold">${gold}</b>
  </div>`;
}
function teamTables() {
  return [greenRoster(), match[1]]
    .map(
      (entries, i) => `<div class="team ${i ? "blue" : "green"}">
    <div class="score-head"><strong>${i ? "Blue" : "Green"} team</strong><span>K/D/A</span><span>Gold ↑</span></div>
    ${entries.slice(0, state.scoreSize).map(scoreRow).join("")}
  </div>`,
    )
    .join("");
}
function score() {
  const teams = teamTables();
  game.innerHTML = `<div class="scene scoreboard"><div class="art"></div>
    <article class="board ${state.scoreSize === 3 ? "small-team" : ""}">
      <div class="score-title"><h1>Match score</h1>${hit("modal/gold", "info", "About gold")}${state.page === "phone-target-scoreboard" ? badge("Target · Ranger") : ""}
        <div class="killscore"><strong>2</strong><span>:</span><strong>1</strong></div>
        ${hit("closeScore", "x", "Close score")}</div>
      ${state.modal === "gold" ? `<aside class="score-note" role="status">Gold ↑  ·  ${info.gold[1]}</aside>` : ""}
      <section class="teams">${teams}</section>
    </article></div>`;
}
const modes = {
  practice: ["Offline practice", "Local · 5 vs 5"],
  shard: ["Shard Causeway", "Local · 3 vs 3"],
  casual: ["Casual PvP", "Online · 5 vs 5"],
  bots: ["VS Bots", "Online · 5 vs 5"],
  ranked: ["Ranked", "Online · Ranked draft"],
};
// Opening the picker must keep the Home scene and the button that opened it.
function homeMode(open) {
  const scene = game.querySelector(".home");
  const trigger = scene.querySelector(".mode");
  scene.inert = open;
  scene.querySelector(".home-signature").hidden = open;
  if (open) {
    overlay();
    game.querySelector(".mode-list [data-do=hide]").focus({ preventScroll: true });
  } else {
    game.querySelector(".veil").remove();
    const [name, detail] = modes[state.mode];
    trigger.querySelector("span").innerHTML = `${name}<small>${detail}</small>`;
    trigger.focus({ preventScroll: true });
  }
}
function home() {
  const id = state.favorite,
    h = heroes[id],
    mode = modes[state.mode];
  const profile = state.profile === null ? assets["p_" + id] : assets["a_" + looks[state.profile].slug];
  const online = !state.page.startsWith("offline-") && state.page !== "connection-states";
  const location = !online ? "Offline" : state.page === "update-required" ? "Update" : "Online";
  const links = [
    ["myHeroes", "heroes", "Heroes"],
    ["collection", "wardrobe", "Appearance"],
    ["go/career-history", "book", "History"],
    ["go/party-lobby", "party", "Party & friends"],
  ];
  game.innerHTML = `<div class="scene home ${state.page === "gamepad" ? "controller" : ""}">
    <div class="art"></div>${motes()}
    <div class="side">
      <button class="identity" data-do="go/career-profile" aria-label="Career profile">
        <span class="medal"><img alt="" src="${profile}"></span>
        <span class="account-name"><b>Northstar</b><small>Level 1 <i></i> ${emblem("rank")} 1,000</small></span>
        ${icon("next")}
      </button>
      <nav>${links.map(([action,mark,label]) =>
        btn(action, action === "myHeroes" ? "Choose favorite hero" : label, emblem(mark) + label)).join("")}</nav>
    </div>
    ${state.modal ? "" : `<span class="home-signature" title="Interface preview">${emblem("gem")} OMOBA</span>`}
    <div class="landing-shadow"></div>
    ${stageFigure(id, "main-hero")}
    <div class="hero-caption">
      ${btn("myHeroes", "Change favorite hero", icon("star", true) + h.name + icon("next"), "hero-link")}
      ${btn("go/face", "Edit face", icon("face"), "home-face")}
    </div>
    <div class="utility">
      <span class="connection ${online ? "" : "away"}">${emblem("signal")} ${location}</span>
      ${hit("go/career-profile","account","Account")}${hit("go/home-help", "info", "How to play")}${hit("go/settings-sound", "menu", "Settings")}
    </div>
    ${state.page === "gamepad" ? '<div class="pad-hint">Ⓐ Select　Ⓑ Back　Ⓨ Heroes</div>' : ""}
    ${state.page === "offline-return-home" ? '<div class="pad-hint">Practice ended · Left the arena</div>' : ""}
    <section class="play">
      ${btn("modal/modes", "Choose mode", `${emblem("arena")}<span>${mode[0]}<small>${mode[1]}</small></span>${icon("up")}`, "mode")}
      ${btn("launch", "Play", emblem("swords") + "Play", "primary")}
    </section></div>`;
}
function appearance() {
  const l = looks[state.look],
    sel = state.look === state.profile;
  const tiles = looks
    .map((a, i) =>
      btn(
        "look/" + i,
        a.name,
        `<span class="face"><img src="${assets["a_" + a.slug]}" alt=""></span><span class="label">${a.name}</span>${i === state.look ? `<i class="tag check">${icon("check")}</i>` : ""}`,
        "tile" + (i === state.look ? " selected" : ""),
        `aria-pressed="${i === state.look}"`,
      ),
    )
    .join("");
  game.innerHTML = `<div class="scene hero-view cosmetics"><div class="art"></div><section class="picker">
    <div class="row-title">${goBack()}<h1>Appearance</h1></div>
    ${appearanceTabs()}
    <div class="roster">${tiles}</div>
    <div class="roster-bar">${link("avatar-motion", "Preview motion")} Profile and class are separate.</div>
    </section><section class="hero-pane">
    <img alt="" class="art-look" src="${assets["a_" + l.slug]}">
    <div class="hero-line"><h2>${l.name}</h2></div><p class="playstyle">${l.author} · ${l.license}</p>
    ${btn("profile", "Set profile portrait", icon(sel ? "check" : "face") + (sel ? "On your profile" : "Set profile portrait"), "primary", sel ? "disabled" : "")}
    </section></div>`;
}
const info = {
  gold: [
    "Gold ↑",
    "Gold earned this round, excluding starting gold. Clear one lane to unlock the enemy base.",
  ],
};
function restrictedMode(id) {
  return ["update-required", "connection-states"].includes(state.page) && !["practice", "shard"].includes(id);
}
function overlay() {
  if (state.modal === "gold") return;
  const modesList = state.modal === "modes";
  const [heading, body] = modesList
    ? [
        "Game mode",
        Object.entries(modes)
          .map(([id, [name, note]]) =>
            btn(
              "mode/" + id,
              name,
              `<strong>${name}</strong><span>${note}</span>${id === state.mode ? icon("check") : ""}`,
              "option",
              restrictedMode(id) ? "disabled" : "",
            ),
          )
          .join(""),
      ]
    : info[state.modal];
  game.insertAdjacentHTML(
    "beforeend",
    `<div class="veil" data-do="hide"><section role="dialog" aria-label="${heading}" class="dialog appear" data-do="stop">
    <div class="dialog-top"><h2>${heading}</h2>${hit("hide", "x", "Close")}</div><div class="dialog-content">${body}</div></section></div>`,
  );
  if (modesList) $(".dialog").classList.add("mode-list");
}
function act(action) {
  const [key, arg] = action.split("/");
  if (handleMirror(key, arg)) return;
  if (key === "expand") {
    document.body.classList.toggle("expanded");
    toolbar();
    scale();
    return;
  }
  if (key === "myHeroes") return navigate("favorite", true);
  if (key === "layout") {
    state.overview = state.filter !== "all" || !state.overview;
    state.filter = "all";
    state.position = 0;
    state.skill = null;
    return draw(true);
  }
  if (key === "role") {
    state.filter = arg;
    state.position = 0;
    state.skill = null;
    return draw(true);
  }
  if (key === "show") {
    state.filter = "all";
    state.skill = null;
    return draw(true);
  }
  if (key === "hero") {
    state.position = $(".roster").scrollTop;
    state.pick = arg;
    state.skill = null;
    return draw();
  }
  if (key === "prev" || key === "more") {
    const grid = $(".roster");
    grid.scrollTop += key === "prev" ? -192 : 192;
    return;
  }
  if (key === "skill") {
    state.skill = state.skill === +arg ? null : +arg;
    return draw();
  }
  if (key === "hide") {
    if (state.page === "mode-select") return navigate("home");
    const closingMode = state.modal === "modes" && game.querySelector(".home");
    state.modal = null;
    state.skill = null;
    if (closingMode) return homeMode(false);
    return draw();
  }
  if (key === "modal") {
    state.modal = arg === "gold" && state.modal === arg ? null : arg;
    if (arg === "modes" && game.querySelector(".home")) return homeMode(true);
    return draw();
  }
  if (key === "mode") {
    if (restrictedMode(arg)) return;
    if (state.page === "update-required")
      return navigate(arg === "shard" ? "shard-picker" : "offline-hero-picker", true);
    state.mode = arg;
    state.modal = null;
    if (state.page === "mode-select") return navigate("home");
    if (game.querySelector(".home .mode") && game.querySelector(".mode-list")) return homeMode(false);
    return draw();
  }
  if (key === "launch") {
    if (state.page.startsWith("offline-") && !["practice", "shard"].includes(state.mode))
      return navigate("connection-states");
    if (state.mode === "practice") return navigate("offline-hero-picker", true);
    if (state.mode === "shard") return navigate("shard-picker", true);
    return navigate("searching");
  }
  if (key === "look") {
    state.look = +arg;
    return draw();
  }
  if (key === "profile") {
    state.profile = state.look;
    return navigate(state.returnTo);
  }
  if (key === "confirm") {
    if (state.page === "favorite") {
      state.favorite = state.pick;
      state.hero = state.pick;
      return navigate(state.returnTo);
    }
    state.practice = state.pick;
    if (["hero-select", "hud-entry"].includes(state.page)) {
      state.mode = "casual";
      state.hero = state.pick;
      return navigate("searching");
    }
    state.bag = [];
    state.gold = 240;
    return navigate(state.mode === "shard" ? "shard-hud" : "offline-practice");
  }
  if (key === "closeScore") return navigate(state.hud === "hud" ? "scoreboard-closed" : state.hud);
  if (key !== "stop") throw new Error("Unknown UI action: " + action);
}
document.addEventListener("click", (e) => {
  const b = e.target.closest("[data-do]");
  if (b && !b.disabled) {
    const focused = b.matches(":focus-visible"),
      action = b.dataset.do;
    const fromGame = game.contains(b);
    act(action);
    if (fromGame) leaveFlow();
    if (focused && action !== "browse")
      document.querySelector('[data-do="' + action + '"]')?.focus({ preventScroll: true });
  } else if (state.skill !== null && game.contains(e.target) && !e.target.closest(".skill-tip"))
    act("hide");
});
