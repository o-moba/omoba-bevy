// The review tools live outside the simulated game viewport.
const ids = Object.keys(screens);
const quick = {
  home: "Home",
  favorite: "Heroes",
  hud: "HUD",
  "offline-hero-picker": "Practice",
  collection: "Appearance",
  scoreboard: "Score",
};
const hints = {
  picker:
    "Filter by role or switch to the full roster. Tap an ability to inspect it. The side star saves a favorite. Play starts the selected mode.",
  home: "Tap your profile, open the party, or choose a mode above Play. The menu beside Help opens Settings.",
  score: "Both teams stay in view. Tap the information icon for gold rules. Close returns to play.",
  battle:
    "Tap the score ribbon, shop, chat or skills. Try the target controls, then open the menu for the match result.",
  party:
    "Fill open seats, rotate the party or inspect the social list. Start a team draft to follow the shared countdown.",
  draft: "Choose a hero and lane, inspect gear and lock in. Advance the example to see both teams load.",
  appearance:
    "A portrait, hero face and equipped weapon have independent selections. Preview changes stay in this tab.",
  career:
    "Explore history, inspect the team breakdown or try a local account example. No messages or credentials leave the page.",
  settings:
    "Switch tabs to inspect controls. Changes are local to the prototype. No game settings are written.",
};
const notes = [
  [
    "01",
    "Fill the roster",
    "Four full cards per row at the reference width. Balance the last rows and keep the selected hero in reach.",
    "offline-hero-picker",
  ],
  [
    "02",
    "Keep both teams visible",
    "Two synchronized columns of five 44-unit rows. Put the gold explanation behind Info.",
    "scoreboard",
  ],
  [
    "03",
    "Give the hero more space",
    "Reserve 251 units for the model. Separate the favorite star from the four skill buttons.",
    "favorite",
  ],
  [
    "04",
    "Preserve the choice",
    "Filtering must not save a different hero. Try Mage → Arc Bolt → Support → Show all.",
    "favorite",
  ],
  [
    "05",
    "Separate identity and play",
    "Keep profile, appearance, class and game mode independent. One Play button follows the mode.",
    "collection",
  ],
  [
    "06",
    "Teach before the clock starts",
    "Keep the local guide short and immediately dismissible. A live match must stay playable.",
    "hud-help",
  ],
  [
    "07",
    "Clear the field",
    "Keep inventory and exit actions visible. Verify the moving HUD with a thumb before changing combat targets.",
    "shop",
  ],
  [
    "08",
    "Simplify settings",
    "Group controls by intent. Preserve return context and keep display reset within reach.",
    "settings-hud",
  ],
  [
    "09",
    "Make lock-in explicit",
    "Show party and queue state, chosen lane, conflicts, lock and loading failures without losing the selection.",
    "draft",
  ],
  [
    "10",
    "Close the loop",
    "Connect results, review and replay. Keep recovery, device management and cosmetics distinct.",
    "result",
  ],
  [
    "11",
    "Make interruption recoverable",
    "Show a clear next action for region, consent, reconnect, update and vote states.",
    "reconnect",
  ],
  [
    "12",
    "Isolate developer tools",
    "Keep diagnostics opt-in and separate from player-facing controls.",
    "debug-tools",
  ],
];
const renderers = {
  picker,
  home,
  score,
  appearance: wardrobe,
  start,
  notice,
  guide,
  card,
  account,
  aura,
  career,
  settings,
  menu,
  debug,
  party,
  queue,
  draft,
  loading,
  battle,
  shop,
  social,
  result,
};
const captures = new Map();
let comparison = "design",
  scope = "All";
const reference = (id = state.page) => captures.get(id) || evidence[id];
const previousDesign = {};
const evidence = {}; // The optional local export can include private captures.
const pickerIds = [
  "favorite",
  "offline-hero-picker",
  "shard-picker",
  "hero-select",
  "hud-entry",
  "hero-select-rejection",
];
const isOffline = (id) => id.startsWith("offline-") || id.startsWith("shard-");
function navigate(id, fromHome = false, direct = false) {
  if (!Object.hasOwn(screens, id)) throw new Error("Unknown route " + id);
  const old = state.page;
  if (["favorite", "collection", "offline-hero-picker", "shard-picker", "hero-select"].includes(id)) {
    if (direct) state.returnTo = "home";
    else if (
      [
        "profile-card",
        "offline-home",
        "offline-return-home",
        "party-lobby",
        "party-stage-three",
        "party-stage-five",
        "offline-practice-controls",
        "home",
      ].includes(old)
    )
      state.returnTo = old;
    else if (screens[old].view !== "appearance") state.returnTo = "home";
  }
  if (id === "home-help")
    state.helpOrigin = !direct && screens[old].view === "settings" ? old : "home-help-closed";
  if (id === "hud-entry" || id === "hero-select-rejection") state.returnTo = "home";
  if (direct) {
    state.overview = false;
    state.activeSkill = 0;
    if (["draft", "loading", "queue"].includes(screens[id].view)) {
      state.ranked = id === "ranked-draft";
      state.partyDraft = id.startsWith("party-");
      state.mode = state.ranked ? "ranked" : "casual";
      state.hero = "mage";
    }
    if (id === "offline-practice-controls") state.matchMenu = "offline-game-menu";
  }
  const view = screens[id].view;
  if (view === "career" && (direct || screens[old]?.view !== "career"))
    state.careerOrigin = direct || !old ? "home" : old;
  Object.assign(state, {
    page: id,
    skill: null,
    modal: null,
    notice: "",
    position: 0,
    filter: "all",
  });
  comparison = "design";
  if (id === "mode-select") state.modal = "modes";
  if (id === "connection-states") state.mode = "practice";
  if (id === "update-required") state.mode = "casual";
  if (id === "favorite")
    state.pick = fromHome ? state.favorite : state.favorite === "warrior" ? "mage" : state.favorite;
  else if (pickerIds.includes(id)) {
    state.mode = id === "shard-picker" ? "shard" : id === "offline-hero-picker" ? "practice" : "casual";
    state.pick = fromHome ? state.favorite : "warrior";
  }
  if (id === "shard-score" && direct) state.practice = "ranger";
  if (id === "collection") state.look = state.profile ?? 0;
  if (view === "home" && isOffline(id)) state.mode = "practice";
  if (view === "party") {
    if (direct || id !== "party-lobby") {
      const count = { "party-stage-three": 3, "party-stage-five": 5, "party-stage-rotated": 5,
        "party-stage-social-scroll": 3, "party-lobby-members": 2 }[id] || 1;
      state.party = Array.from({ length: count - 1 }, (_, i) => i);
    }
  }
  if (id === "searching") {
    state.hero = pickerIds.includes(old) ? state.pick : state.favorite;
    if (!["bots", "ranked", "casual"].includes(state.mode)) state.mode = "casual";
  }
  if (["party-stage-draft", "draft", "ranked-draft"].includes(id)) {
    state.partyDraft = id === "party-stage-draft";
    state.ranked = id === "ranked-draft";
    if (direct) state.hero = "mage";
    if (state.ranked && ["warrior", "ranger"].includes(state.hero)) state.hero = "mage";
  }
  if (id === "hud" && direct) state.practice = "mage";
  if (id === "offline-reentered-wildspark") state.practice = "wildspark";
  if (id === "shard-hud" && direct) state.practice = "ranger";
  if (id === "in-match-first") {
    state.practice = state.hero;
    state.bag = [];
    state.gold = 240;
  }
  if (
    direct &&
    ["battle", "social", "shop", "score", "menu", "guide", "notice", "debug", "result"].includes(view)
  ) {
    state.hud = id.startsWith("shard-") ? "shard-hud" : isOffline(id) ? "offline-practice" : "hud";
    state.bag = [];
    state.gold = 240;
  }
  if (
    ["hud", "offline-practice", "shard-hud", "offline-reentered-wildspark", "in-match-first"].includes(
      id,
    )
  )
    state.hud = id === "in-match-first" ? "hud" : id;
  if (view === "menu" && id !== "offline-practice-controls") state.matchMenu = id;
  if (view === "settings" && (direct || screens[old]?.view === "home"))
    state.matchMenu = "game-menu";
  if (id === "shard-score") state.hud = "shard-hud";
  state.online = !isOffline(state.hud);
  state.scoreSize = state.hud === "shard-hud" ? 3 : 5;
  if (direct && view === "score" && state.scoreSize === 5) state.practice = "cinderforge";
  if (id === "shop-purchase" && !state.bag.length) {
    state.bag = [0];
    state.gold = 240 - catalog.items[0].cost;
  }
  if (!replaying) {
    currentFlow = null;
    if (location.hash !== screenHash()) location.hash = screenHash();
  }
  draw(true);
}
function draw(reveal = false) {
  const entry = screens[state.page];
  // Keep the painted layer during panel updates, but clear old overlays.
  const scene = game.querySelector(":scope > .vista > .frame")?.parentElement;
  if (scene && game.dataset.view === entry.view) {
    scene.inert = false;
    for (const child of [...game.children]) if (child !== scene) child.remove();
  } else game.replaceChildren();
  game.dataset.screen = state.page;
  game.dataset.view = entry.view;
  renderers[entry.view](reveal);
  if (state.modal) overlay();
  for (const [name, [selector]] of Object.entries(entry.controls || {})) {
    const target = game.querySelector(selector);
    if (!target) throw new Error(`Missing HTML control ${state.page} / ${name}`);
    target.dataset.bevy = name;
  }

  if ($(".veil")) game.querySelector(".scene").inert = true;
  if ($(".comms")) game.querySelector(".field-view").inert = true;
  if (state.notice) showNotice(state.notice);
  if (!replaying) toolbar();
  scale();
}
function showNotice(text) {
  game.querySelector(":scope > .toast")?.remove();
  game.insertAdjacentHTML("beforeend", `<div class="toast" role="status">${esc(text)}</div>`);
}
function toolbar() {
  const key = state.page,
    s = screens[key],
    index = ids.indexOf(key);
  $("#screens").innerHTML = Object.entries(quick)
    .map(([id, title]) =>
      btn(
        "open/" + id,
        title,
        icon({ "offline-hero-picker": "practice", hud: "play", scoreboard: "score" }[id] || id) + title,
        id === key ? "active" : "",
        `aria-pressed="${id === key}"`,
      ),
    )
    .join("");
  for (const [id, key, label] of [
    ["reset", "reset", "Reset prototype"],
    ["expand", document.body.classList.contains("expanded") ? "shrink" : "expand", "Toggle large view"],
  ]) {
    const b = $("#" + id);
    b.innerHTML = icon(key);
    b.title = label;
    b.setAttribute("aria-label", label);
  }
  $("#browse").innerHTML = icon("dense") + " Screens <b>" + ids.length + "</b>";
  $("#caption").innerHTML = currentFlow
    ? flowCaption()
    : `<span><b>${s.title}</b>　${hints[s.view] || "Interactive design example. Use the screen index or arrows to review adjacent states."}</span><div class="stepper">${hit("step/prev", "back", "Previous screen")}<span>${index + 1} / ${ids.length}</span>${hit("step/next", "next", "Next screen")}</div>`;
  $("#mapping").innerHTML =
    `<span class="eyebrow">${s.group}　·　${reference() ? "Bevy frame attached" : s.kind === "Gap" ? "Native capture gap" : s.kind === "Mapped" ? "Capture mapped" : "Additional design"}</span><h2>${s.title} <code>#${key}</code></h2>`;
  $("#source-info").innerHTML =
    `<div><small>Bevy source</small><code>${s.source}</code>${(s.bindings || []).map((v) => `<small>${v}</small>`).join("")}</div>
 <div><small>Native reference</small>${s.frame ? `<code>${s.run} / ${s.frame}</code><small>${s.profiles.join(" · ")}</small>` : s.kind === "Gap" ? "Missing from the capture harness" : "No dedicated harness frame"}</div>
 <div><small>Implementation</small><button data-do="plan">TODO ${s.task}　↘</button><small>${esc(s.parity || "Design target · parity pending")}</small></div>`;
  const controls = Object.entries(s.controls || {});
  $("#anchors").innerHTML = controls.length
    ? `<small>Locate Bevy controls</small>${controls.map(([name, [, file]]) => btn("locate/" + name, name, name, "", `title="${file}"`)).join("")}`
    : "";
  const stageSwitch = $("#stage-art");
  const onStage = game.querySelector(".main-hero, .preview-figure[data-hero]");
  stageSwitch.hidden = !onStage || !assets["lead_" + onStage.dataset.hero];
  stageSwitch.disabled = comparison !== "design";
  stageSwitch.setAttribute("aria-pressed", showModels);
  stageSwitch.title = showModels ? "Return to the illustrated pose" : "See the in-game pose";
  const native = reference();
  const previous = previousDesign[key];
  const modes = [["design","HTML"]];
  if (previous) modes.push(["before","Before"]);
  if (native) modes.push(["bevy","Bevy"], ["overlay","Overlay"]);
  $("#switcher").innerHTML = modes.length > 1
    ? modes.map(([id,title]) => btn(
        "compare/" + id, title, title, comparison === id ? "active" : "",
        `aria-pressed="${comparison === id}"`,
      )).join("")
    : "";
  $("#clear-capture").hidden = !captures.has(key);
  const shot = $("#baseline");
  const ref = comparison === "before" ? previous : native;
  shot.hidden = comparison === "design" || !ref;
  game.inert = !shot.hidden;
  $("#compare-controls").hidden = shot.hidden;
  $("#blend").parentElement.hidden = comparison !== "overlay";
  if (!shot.hidden) {
    shot.src = ref;
    shot.alt = comparison === "before" ? "Earlier reference frame" : "Bevy screenshot";
    shot.style.opacity = comparison === "overlay" ? $("#blend").value / 100 : 1;
    $("#compare-note").textContent = comparison === "before"
      ? "Earlier reference · select HTML to return to the interactive design"
      : captures.has(key)
        ? "Local capture · original aspect ratio"
        : "Recorded Bevy frame · sample data, camera and player may differ";
  }
}
function inventory() {
  const query = $("#query").value.trim().toLowerCase().replace(/^#/, "");
  const showFlows = scope === "Flows";
  $(".finder-top h2").textContent = showFlows ? "Flow map" : "Screen index";
  $("#inventory").classList.toggle("flow-list", showFlows);
  const inScope = (id, group) =>
    group === "All" || (group === "Bevy" ? !!reference(id) : group === screens[id].kind);
  const filtered = ids.filter((id) => inScope(id, scope) && screenMatches(id, query));
  $("#types").innerHTML = Object.entries({
    All: "All",
    ...(ids.some((id) => reference(id)) ? { Bevy: "With Bevy frame" } : {}),
    Mapped: "Mapped",
    Gap: "Gaps",
    Additional: "Additional",
    Flows: "Flows",
  })
    .map(([k, v]) =>
      btn(
        "scope/" + k,
        v,
        v +
          " " +
          (k === "Flows"
            ? Object.keys(flows).length
            : ids.filter((id) => inScope(id, k)).length),
        k === scope ? "active" : "",
      ),
    )
    .join("");
  $("#inventory").innerHTML = showFlows
    ? flowMap(query)
    : [...new Set(filtered.map((id) => screens[id].group))]
        .map(
          (g) =>
            `<section><h3>${g}</h3><div>${filtered
              .filter((id) => screens[id].group === g)
              .map((id) =>
                btn(
                  "open/" + id,
                  screens[id].title,
                  `<span>${screens[id].title}</span><code>#${id}</code>`,
                  id === state.page ? "active" : "",
                ),
              )
              .join("")}</div></section>`,
        )
        .join("") || "<p>No matching screens. Try another name or category.</p>";
}
function handleMirror(key, arg) {
  state.notice = "";
  if (key === "open") {
    $("#index").close();
    navigate(arg, false, true);
  } else if (key === "go" || (arg === undefined && Object.hasOwn(screens, key)))
    navigate(key === "go" ? arg : key);
  else if (key === "stageArt") {
    const model = game.querySelector(".main-hero, .preview-figure[data-hero]");
    if (!model || !assets["lead_" + model.dataset.hero]) return;
    showModels = !showModels;
    model.src = assets[(showModels ? "m_" : "lead_") + model.dataset.hero];
    model.classList.toggle("maquette", showModels);
    model.classList.toggle("illustration", !showModels);
    toolbar();
  } else if (key === "reset") {
    showModels = false;
    state = initial();
    navigate("favorite", false, true);
  } else if (key === "replay") {
    const [name, number] = arg.split("@");
    return replayFlow(name, Number(number));
  } else if (key === "leaveFlow") leaveFlow();
  else if (key === "browse" || key === "flowMap") {
    $("#query").value = "";
    scope = key === "flowMap" ? "Flows" : "All";
    inventory();
    $("#index").showModal();
    $("#query").focus();
    $("#inventory").scrollTop = 0;
  } else if (key === "dismiss") $("#index").close();
  else if (key === "scope") {
    scope = arg;
    inventory();
    $("#inventory").scrollTop = 0;
  } else if (key === "step")
    navigate(
      ids[(ids.indexOf(state.page) + (arg === "next" ? 1 : -1) + ids.length) % ids.length],
      false,
      true,
    );
  else if (key === "plan") {
    $("#workflow").open = true;
    $("#task-" + screens[state.page].task.slice(0, 2)).scrollIntoView({ block: "center" });
  } else if (key === "compare") {
    comparison = arg;
    toolbar();
  } else if (key === "clear") {
    URL.revokeObjectURL(captures.get(state.page));
    captures.delete(state.page);
    comparison = "design";
    toolbar();
  } else if (key === "locate") {
    comparison = "design";
    state.modal = null;
    draw();
    const el = game.querySelector('[data-bevy="' + arg + '"]');
    el.classList.add("found-control");
    el.scrollIntoView({ block: "nearest", inline: "nearest" });
    setTimeout(() => el.classList.remove("found-control"), 2400);
  } else if (key === "back") navigate(backDestination());
  else if (key === "note") {
    state.notice = arg;
    draw();
  } else return panelAction(key, arg) || matchAction(key, arg);
  return true;
}
function backDestination() {
  const { page, matchMenu, hud } = state;
  if (isCareerTab(page)) return state.careerOrigin || "home";
  if (pickerIds.includes(page) || page === "collection") return state.returnTo;
  const view = screens[page].view;
  return (
    {
      "hud-help": hud,
      "home-help": state.helpOrigin || "home-help-closed",
      "offline-practice-controls": "offline-game-menu",
      "match-menu": hud,
      "offline-game-menu": hud,
      "career-result": "career-history",
      "career-result-bottom": "career-result",
      "career-friend-profile": "career-friends-list",
      "debug-console": "debug-tools",
      "debug-hud": "debug-tools",
    }[page] ||
    {
      settings: matchMenu,
      career: "career-profile",
      appearance: page === "collection" ? "home" : "collection",
      battle: state.online ? "match-menu" : "offline-game-menu",
      score: hud,
      social: hud,
      shop: hud,
      debug: "game-menu",
      aura: "career-profile",
      account: "avatar-studio",
    }[view] ||
    "home"
  );
}
$("#query").oninput = inventory;
$("#query").onkeydown = (e) => {
  if (e.key === "Enter") $("#inventory button")?.click();
};
$("#capture").onchange = (e) => {
  const file = e.target.files[0];
  e.target.value = "";
  if (!file) return;
  const key = state.page;
  const url = URL.createObjectURL(file);
  const image = new Image();
  image.onload = () => {
    if (captures.has(key)) URL.revokeObjectURL(captures.get(key));
    captures.set(key, url);
    if (state.page === key) {
      comparison = "overlay";
      toolbar();
    }
  };
  image.onerror = () => {
    URL.revokeObjectURL(url);
    $("#caption span").textContent = "Could not load this screenshot. Choose a PNG, JPEG or WebP.";
  };
  image.src = url;
};
$("#blend").oninput = () => {
  $("#baseline").style.opacity = $("#blend").value / 100;
};
$("#plan").addEventListener("click", () => $("#stage").scrollIntoView({ block: "center" }));
$("#plan").innerHTML = notes
  .map(
    ([number, title, body, key]) =>
      `<button id="task-${number}" data-do="open/${key}"><b>${number}　${title} ↗</b><span>${body}</span></button>`,
  )
  .join("");
window.addEventListener("keydown", (e) => {
  if (e.key !== "Escape" || $("#index").open) return;
  if (comparison !== "design") act("compare/design");
  else if (currentFlow && !document.body.classList.contains("expanded")) leaveFlow();
  else if (state.modal || state.skill !== null) act("hide");
  else if (document.body.classList.contains("expanded")) act("expand");
  else act("back");
});
function deepLink() {
  const id = location.hash.slice(1);
  const path = /^flow\/([a-z0-9-]+)\/(\d+)$/.exec(id);
  if (path && replayFlow(path[1], Number(path[2]))) return;
  navigate(Object.hasOwn(screens, id) ? id : "home", false, true);
}
window.addEventListener("hashchange", () => {
  if (location.hash !== screenHash()) deepLink();
});
deepLink();
