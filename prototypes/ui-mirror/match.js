// Matchmaking and battle states use local fixtures, with no game clock or network.
const teammates = ["Northstar", "Zephyr", "Bamboo", "Rune", "Amber"];
const lineup = () => [state.hero, "ranger", "cleric", "warden", "wildspark"];
function party() {
  const id = state.page;
  const crowd = id === "party-lobby-members";
  const rotated = id === "party-stage-rotated";
  const slots = lineup()
    .map((hero, i) =>
      i >= state.party
        ? btn("invite/" + i, "Fill open slot", `<b>＋</b><small>Invite</small>`, "empty-slot")
        : btn(
            i === 0 ? "go/favorite" : "remove/" + i,
            i === 0 ? "Choose hero" : "Remove " + teammates[i],
            `${figure(hero, "teammate")}<b>${teammates[i]}</b><small>${i === 0 ? "★ Leader" : "Ready"}</small>`,
            "member",
          ),
    )
    .join("");
  const social = [...teammates.slice(1), "Siren", "Comet", "Drift", "Mist", "Kite"]
    .map((name, i) =>
      btn(
        i + 1 < state.party ? "remove/" + (i + 1) : "invite/" + i,
        "Invite " + name,
        `${portrait(Object.keys(heroes)[i + 1], 26)}<strong>${name}</strong><span>${i + 1 < state.party ? "In party" : state.party === 5 ? "Full" : "Invite"}</span>`,
        "entry",
      ),
    )
    .join("");
  frame(
    "Party",
    `<div class="party-stage"><div class="platform ${rotated ? "rotated" : ""}"><div class="seats">${slots}</div>
 ${actions(link("career-friends-list", "Friends"), state.party === 5 ? link(rotated ? "party-stage-five" : "party-stage-rotated", "Rotate") : link("party-stage-five", "Fill party"), link("party-stage-draft", "Play vs bots", true))}
 </div><div class="surface people">${badge(crowd ? "Invites" : "Online on this server")}${crowd ? listItem("invitation", "Zephyr", "Invite") : ""}<div class="scroll">${social}</div></div></div>`,
    `<b>${state.party} / 5</b>　${link("server-entry", "Change server")}`,
  );
  if (id === "party-stage-social-scroll") $(".people .scroll").scrollTop = 220;
}
function queue() {
  const real = state.page === "searching-real";
  const ranked = state.mode === "ranked";
  frame(
    "Matchmaking",
    `<div class="center-stage">${badge(ranked ? "Ranked · 5 vs 5" : state.mode === "bots" ? "VS Bots" : "Casual PvP")}
 <h2>${real ? "Ready check" : "Searching for a match"}</h2><div class="pips">${Array.from({ length: 10 }, (_, i) => `<i class="${i < (real ? 6 : 2) ? "found" : ""}"></i>`).join("")}</div>
 <p>${real ? "6 of 10 accepted · Confirm within 15s" : "2 of 10 ready · 00:06"}</p>
 ${actions(link("home", real ? "Decline" : "Cancel"), link(real ? (ranked ? "ranked-draft" : "draft") : "searching-real", real ? "Accept match" : "Advance queue", true))}</div>`,
    link("resume-match", "Resume example"),
  );
}
function draft() {
  const id = state.page;
  const locked = id === "draft-locked",
    err = id === "draft-error",
    ranked = state.ranked || id === "ranked-draft";
  const avatar = id === "draft-avatars",
    weapons = id === "draft-weapons";
  const members = lineup()
    .map(
      (h, i) =>
        `<div>${portrait(h, 31)}<span>${teammates[i]}<small>${roles[i ? heroes[h].role : state.lane]}</small></span>${i || locked ? icon("check") : ""}</div>`,
    )
    .join("");
  const pool = Object.keys(heroes)
    .map((h) => {
      const taken = ranked && ["ranger", "warrior"].includes(h);
      return btn(
        "inspect/" + h,
        heroes[h].name,
        portrait(h, 38),
        h === state.hero ? "selected" : "",
        taken || locked ? "disabled" : "",
      );
    })
    .join("");
  const avatars = looks
    .map((a, i) =>
      btn(
        "sample/" + i,
        a.name,
        `<img src="${assets["a_" + a.slug]}" alt="">`,
        i === state.look ? "selected" : "",
      ),
    )
    .join("");
  const gear = ["Class default", "Swift Grip", "Ember Blade"]
    .map((w) => actionButton("weapon/" + w, w, w === state.weapon))
    .join("");
  const next = state.partyDraft ? "party-stage-countdown" : "prematch-countdown";
  const selectTab = state.partyDraft ? "party-stage-draft" : ranked ? "ranked-draft" : "draft";
  frame(
    ranked ? "Ranked draft" : "Assemble your team",
    `<div class="draft-layout"><div class="surface mates">${badge("Your team")}${members}</div>
 <div class="draft-model">${figure(state.hero)}<h3>${heroes[state.hero].name}</h3>${badge(locked ? "Locked" : ranked ? "Your turn" : state.partyDraft ? "Party leader" : "Picking")}</div>
 <div class="surface options">${locked ? badge("Choice locked") : tabs({ [selectTab]: "Classes", "draft-avatars": "Avatars", "draft-weapons": "Weapons" })}
 ${locked ? `<div class="locked">${icon("check")}<h3>Waiting for your team</h3><p>${roles[state.lane]} · ${state.weapon}</p></div>` : weapons ? `<div class="gear">${gear}</div>` : `<div class="draft-grid">${avatar ? avatars : pool}</div>`}
 ${locked ? actions(link(selectTab, "Unlock"), link(next, "Team ready", true)) : `<div class="lock-row">${actionButton("cycleLane", "Lane · " + roles[state.lane])}${link("draft-locked", "Lock in", true)}</div>`}</div></div>`,
    ranked ? "One pick per hero · 18s" : locked ? "4 / 5 ready" : "Choose your lane · 24s",
  );
  if (err)
    message(
      "Roster changed",
      "Check the new lineup before locking in again.",
      link("draft", "Review team", true),
      "go/draft",
    );
}
const tips = [
  "Follow your minions into tower range.",
  "Recall at low health to heal at base.",
  "Clear one lane to reach the enemy base.",
];
function loading() {
  const id = state.page,
    countdown = id.endsWith("countdown"),
    party = id.startsWith("party-"),
    failed = id === "loading-failed";
  if (id === "loading-shell" || failed) {
    frame(
      "Entering the Verdant",
      `<div class="center-stage loading-shell"><h2>${failed ? "Connection problem" : "Connecting…"}</h2>${progress(failed ? 26 : 58)}<p>${failed ? "A player could not load. Return to the draft or retry." : "Preparing built-in hero materials."}</p><div class="loading-tip">${hit("tip/prev", "back", "Previous tip")}<span>${tips[state.tip]}</span>${hit("tip/next", "next", "Next tip")}</div>${actions(link(failed ? "draft" : "home", "Cancel"), link(failed ? "loading-shell" : "loading-teams", failed ? "Retry" : "View teams", true))}</div>`,
    );
    return;
  }
  const teams = [lineup(), match[1].map((row) => row[1])]
    .map((team, side) => {
      const seats = team.map((h, j) => {
        const name = side ? match[1][j][0] : teammates[j];
        const me = !side && j === 0;
        const ready = countdown || j !== team.length - 1;
        return `<div class="load-player ${me ? "mine" : ""}">
          ${portrait(h, 30)}
          <div><b>${name}${me ? " · You" : ""}</b><small>${heroes[h].name} · ${roles[heroes[h].role]}</small></div>
          <span class="${ready ? "ready" : ""}">${ready ? "Ready" : "Loading"}</span>
        </div>`;
      });
      return `<section class="load-side"><strong>${side ? "Opponents" : "Your team"} · ${team.length}</strong>${seats.join("")}</section>`;
    })
    .join("");
  frame(
    countdown ? "Team ready" : "Entering the Verdant",
    `<div class="loadout"><div class="load-teams">${teams}</div><div class="loading-summary"><b>${countdown ? 10 : 8} / 10 players ready</b><span>${countdown ? "Your battlefield and heroes are ready." : "Loading hero models…"}</span>${link(countdown ? (party ? "party-stage-loading" : "loading-teams") : "in-match-first", countdown ? "Start loading" : "Enter match", true)}</div></div>`,
    (party ? "Party · " : "") + (countdown ? "Starts in 3s" : "Waiting for all players"),
  );
}
const targets = {
  hero: ["Zephyr · Ranger", 68],
  minion: ["Melee minion", 42],
  structure: ["Outer tower", 87],
  neutral: ["Neutral monster", 54],
};
function sceneMap() {
  return `<svg class="minimap" viewBox="0 0 100 100" aria-hidden="true">
 <path stroke="#b7b273" stroke-width="3" fill="none" d="M9 91V9H91V91H9L91 9"/><path d="M9 9 91 91" stroke="#326059" stroke-width="4"/>
 ${[
   [10, 87],
   [10, 64],
   [10, 40],
   [33, 66],
   [44, 56],
   [41, 91],
   [67, 91],
   [61, 40],
   [90, 10],
   [90, 48],
   [89, 67],
   [38, 10],
   [66, 10],
 ]
   .map(
     ([x, y], i) =>
       `<circle cx="${x}" cy="${y}" r="${i === 0 || i === 8 ? 4 : 2.5}" fill="${i < 7 ? "#57e9ac" : "#64aeff"}"/>`,
   )
   .join("")}
 <circle cx="40" cy="60" r="7" stroke="#f7d98e" stroke-width="2" fill="none"/></svg>`;
}
function battle() {
  const id = state.page,
    hero = state.practice,
    h = heroes[hero],
    local = !state.online,
    shard = state.scoreSize === 3;
  const first = id === "in-match-first",
    dead = id === "respawn-defeat",
    fight = id === "hud-lane-fight";
  const target = id.startsWith("target-")
    ? id.slice(7)
    : id === "offline-target" || fight
      ? "hero"
      : null;
  const clock = first ? "00:00" : shard ? "03:21" : "04:19";
  const allies = lineup()
    .filter((x) => x !== hero)
    .slice(0, state.scoreSize - 1);
  const skills = h.skills
    .map(([name], i) =>
      btn(
        "ability/" + i,
        name,
        `<i style="background-image:url('${assets["skills" + h.atlas]}');background-size:400% ${h.rows * 100}%; background-position:${(i * 100) / 3}% ${(h.row * 100) / Math.max(1, h.rows - 1)}%"></i><b>${[22, 26, 24, 54][i]}</b>`,
        "cast c" + i,
      ),
    )
    .join("");
  const skill = state.activeSkill || 0;
  game.innerHTML = `<div class="scene field-view ${shard ? "bridge" : ""} ${dead ? "dead" : ""}">
 <div class="terrain"><div class="lane"></div><div class="sanctuary"></div><div class="tower"></div></div>
 <div class="hud-map">${sceneMap()}${actionButton("go/shop", state.gold + " g")}</div>
 <div class="allies">${allies.map((x) => portrait(x, 25)).join("")}</div>
 <div class="hud-nav">${hit("go/" + (local ? "offline-game-menu" : "match-menu"), "menu", "Menu")}${hit("go/" + (local ? "offline-local-chat" : "chat"), "chat", "Chat")}${hit("go/reaction-wheel", "face", "Reaction")}</div>
 ${btn("go/" + (shard ? "shard-score" : "scoreboard"), "Match score", `<b>${first ? 0 : 2}</b> / <b>${first ? 0 : 1}</b>　${clock}　0/0/0`, "score-ribbon")}
 ${target ? `<div class="locked-target">${targets[target][0]}${progress(targets[target][1])}</div>` : ""}
 ${fight || target === "hero" ? figure("ranger", "enemy-model") : ""}
 <div class="character"><strong>6　${local ? "Practice 1" : "Northstar"}</strong>${progress(fight ? 51 : 98)}${figure(hero, "field-hero")}</div>
 ${id === "reaction-bubble" ? btn("go/" + state.hud, "Dismiss reaction", state.reaction, "bubble") : ""}
 ${id === "hud-shop-closed" ? `<div class="bought">${state.bag.length || 1} item equipped</div>` : ""}
 ${btn("go/hud-lane-fight", "Move into lane", "<i></i>", "joystick")}
 <div class="utility-casts">${actionButton("go/" + (id === "offline-target" ? "shop" : state.online ? "shop-away" : "offline-target"), id === "offline-target" ? "At base" : "Recall")}${hit("go/target-neutral", "target", "Neutral target")}${hit("go/hud-help", "info", "Controls guide")}</div>
 ${skills}${btn("go/target-hero", "Attack hero", icon("attack") + "ATK", "attack")}
 ${btn("go/target-structure", "Target structure", "Tower", "tower-btn")}${btn("go/target-minion", "Target minion", "Minion", "minion-btn")}
 ${first ? '<div class="objective practice-coach">Game menu · Controls guide</div>' : ""}
 ${id === "offline-practice" ? '<div class="objective practice-coach">Move with the left stick · Hold Attack to fight</div>' : ""}
 ${id === "skill-description" ? `<aside class="skill-card"><header><h3>${h.skills[skill][0]}</h3>${hit("go/" + state.hud, "x", "Close ability")}</header><p>${h.skills[skill][1]}</p></aside>` : ""}
 </div>`;
  if (dead)
    message(
      "Respawning in 8s",
      "You can inspect the score or prepare your next purchase while waiting.",
      link("defeat", "Defeat example") + link("hud", "Respawn", true),
      "go/hud",
    );
}
const itemIcon = (i) =>
  `<i class="item-art">${i < 6 ? `<img alt="" src="${assets["item" + i]}">` : icon(i % 2 ? "star" : "attack")}</i>`;
function shop() {
  const away = state.page === "shop-away";
  const products = catalog.items
    .map((item, i) => {
      const own = state.bag.includes(i);
      return btn(
        "buy/" + i,
        item.name,
        `${itemIcon(i)}<span><b>${item.name}</b><small>${item.description}</small></span><strong>${own ? "Owned" : item.cost + "g"}</strong>`,
        "product" + (own ? " owned" : ""),
        own || away ? "disabled" : "",
      );
    })
    .join("");
  frame(
    "Sanctuary shop",
    `<div class="shop-layout"><div class="products scroll">${products}</div><aside class="surface inventory">${badge("Equipment")}<h2>${state.gold} gold</h2>
 <div class="bag">${Array.from({ length: 6 }, (_, i) => (state.bag[i] === undefined ? "<i></i>" : itemIcon(state.bag[i]))).join("")}</div>
 <p>${away ? "Return to your base to buy." : state.bag.length ? catalog.items[state.bag.at(-1)].name + " equipped." : "Tap an item to buy."}</p>
 ${link(away ? "shop" : state.online ? "hud-shop-closed" : state.hud, away ? "Return to base" : "Back to match", true)}</aside></div>`,
    "Inventory · " + state.bag.length + "/6",
    "",
    "go/" + state.hud,
  );
}
function social() {
  battle();
  const local = state.page === "offline-local-chat";
  if (state.page === "reaction-bubble") return;
  if (state.page === "reaction-wheel") {
    game.insertAdjacentHTML(
      "beforeend",
      `<div class="veil"><div class="wheel">${["👍", "👎", "♥", "😄"].map((sym, i) => btn("react/" + i, ["Thumbs up", "Thumbs down", "Heart", "Laugh"][i], sym)).join("")}${hit("go/" + state.hud, "x", "Cancel")}</div></div>`,
    );
    return;
  }
  game.insertAdjacentHTML(
    "beforeend",
    `<div class="comms"><header>${badge(local ? "Local chat" : state.channel + " chat")}${hit("go/" + state.hud, "x", "Close chat")}</header>
 ${actions(...["Team", "Match"].map((c) => actionButton("channel/" + c, c, c === state.channel)), link("reaction-wheel", "React"))}
 <div class="scroll"><p>${local ? "Practice 1　♥" : "Zephyr　Group near the tower."}</p>${state.messages
   .filter((m) => m.channel === state.channel)
   .map((m) => `<p>You　${esc(m.text)}</p>`)
   .join("")}</div>
 <div class="compose"><input id="chat" maxlength="160" placeholder="Message your team…" aria-label="Sample message">${actionButton("send", "Send", true)}</div></div>`,
  );
  $(".comms .scroll").scrollTop = 9999;
  $("#chat").onkeydown = (e) => {
    if (e.key === "Enter") act("send");
  };
}
function result() {
  const id = state.page,
    lost = id === "defeat",
    empty = id === "post-match",
    saved = id === "post-match-real",
    interrupted = id === "interrupted";
  const title = empty
    ? "Match complete"
    : interrupted
      ? "Match interrupted"
      : lost
        ? "Defeat"
        : "Victory";
  game.innerHTML = `<div class="scene outcome ${lost ? "lost" : ""}"><section>${badge(interrupted ? "Remade" : empty ? "No result data" : saved ? "Progress saved" : state.online ? "Match complete" : "Local practice result")}
 <h1>${title}</h1>
 <p>${empty ? "Waiting for match details." : interrupted ? "This match ended early. No rating change." : (lost ? "Blue" : "Green") + " destroyed the enemy base."}</p>
 ${empty || interrupted ? "" : actions(stat(lost ? "1 / 2 / 0" : "2 / 1 / 4", "K / D / A"), stat("4 235", "Gold earned"), stat(saved ? "+18" : "13:52", saved ? "Rating" : "Duration"))}
 ${actions(link("home", "Back to menu"), saved ? link("career-result", "Breakdown") : "", link(state.online ? "searching" : state.scoreSize === 3 ? "shard-picker" : "offline-hero-picker", "Play again", true))}</section>${figure(state.practice, "outcome-hero")}</div>`;
}
function matchAction(key, arg) {
  if (key === "invite" || key === "remove") {
    if (state.party === 5 && key === "invite") {
      state.notice = "Party full";
      draw();
      return true;
    }
    state.party = Math.max(1, Math.min(5, state.party + (key === "invite" ? 1 : -1)));
    navigate("party-lobby");
  } else if (key === "cycleLane") {
    const lanes = Object.keys(roles).slice(1);
    state.lane = lanes[(lanes.indexOf(state.lane) + 1) % lanes.length];
    draw();
  } else if (key === "tip") {
    state.tip = (state.tip + (arg === "next" ? 1 : tips.length - 1)) % tips.length;
    draw();
  } else if (key === "ability") {
    state.activeSkill = +arg;
    navigate("skill-description");
  } else if (key === "react") {
    state.reaction = ["👍", "👎", "♥", "😄"][+arg];
    navigate("reaction-bubble");
  } else if (key === "send") {
    const text = $("#chat").value.trim();
    if (text) {
      state.messages.push({ channel: state.channel, text });
      draw();
    } else $("#chat").focus();
  } else if (key === "buy") {
    const item = catalog.items[+arg];
    if (state.page === "shop-away" || state.bag.includes(+arg)) return true;
    if (state.bag.length === 6 || item.cost > state.gold) {
      const scroll = $(".products").scrollTop;
      state.notice =
        state.bag.length === 6 ? "Inventory full" : `Need ${item.cost - state.gold} more gold`;
      draw();
      $(".products").scrollTop = scroll;
    } else {
      state.gold -= item.cost;
      state.bag.push(+arg);
      navigate("shop-purchase");
    }
  } else return false;
  return true;
}
