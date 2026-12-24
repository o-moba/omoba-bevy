// Matchmaking and battle states use local fixtures, with no game clock or network.
const teammates = ["Northstar", "Zephyr", "Bamboo", "Rune", "Amber"];
const lineup = () => [state.hero, "ranger", "cleric", "warden", "wildspark"];
const onlineNames = [...teammates.slice(1), "Siren", "Comet", "Drift", "Mist", "Kite"];
function party() {
  const crowd = state.page === "party-lobby-members";
  const rotated = state.page === "party-stage-rotated";
  const social = onlineNames.map((name, i) =>
    btn("invite/" + i, "Invite " + name,
      `${portrait(Object.keys(heroes)[i + 1], 26)}<strong>${name}</strong><span></span>`, "entry"),
  ).join("");
  frame(
    "Party",
    `<div class="party-stage"><div class="platform ${rotated ? "rotated" : ""}"><div class="seats"></div>
 ${actions(link("career-friends-list", "Friends"), btn("go/party-stage-five", "Fill party", "Fill party", "choice fill-party"), link("party-stage-draft", "Play vs bots", true))}
 </div><div class="surface people">${badge(crowd ? "Invites" : "Online on this server")}${crowd ? listItem("invitation", "Zephyr", "Invite") : ""}<div class="scroll">${social}</div></div></div>`,
    `<b></b>　${link("server-entry", "Change server")}`,
  );
  updateParty();
  if (state.page === "party-stage-social-scroll") $(".people .scroll").scrollTop = 220;
}
// Retain the rail and its rows across roster changes, including a focused invite.
function updateParty() {
  const full = state.party.length === 4;
  $(".trail b").textContent = (state.party.length + 1) + " / 5";
  const fill = $(".platform .fill-party");
  fill.textContent = full ? "Rotate" : "Fill party";
  fill.setAttribute("aria-label", fill.textContent);
  fill.dataset.do = "go/" + (full && state.page !== "party-stage-rotated" ? "party-stage-rotated" : "party-stage-five");
  const seats = $(".seats");
  lineup().forEach((hero, i) => {
    const member = i === 0 ? -1 : state.party[i - 1] ?? null;
    const current = seats.children[i];
    if (current?.dataset.member === String(member)) return;
    const name = i === 0 ? teammates[0] : onlineNames[member];
    const slot = member === null
      ? btn("fillSeat", "Fill open slot", "<b>＋</b><small>Invite</small>", "empty-slot")
      : btn(i === 0 ? "go/favorite" : "remove/" + member, i === 0 ? "Choose hero" : "Remove " + name,
          `${figure(hero, "teammate")}<b>${name}</b><small>${i === 0 ? "★ Leader" : "Ready"}</small>`, "member");
    if (current) current.outerHTML = slot;
    else seats.insertAdjacentHTML("beforeend", slot);
    seats.children[i].dataset.member = String(member);
  });
  game.querySelectorAll(".people .scroll button").forEach((row, i) => {
    const joined = state.party.includes(i);
    row.dataset.do = (joined ? "remove/" : "invite/") + i;
    row.setAttribute("aria-label", (joined ? "Remove " : "Invite ") + onlineNames[i]);
    row.querySelector("span").textContent = joined ? "In party" : full ? "Full" : "Invite";
  });
}
function queue() {
  const real = state.page === "searching-real";
  const ranked = state.mode === "ranked";
  frame(
    "Matchmaking",
    `<div class="center-stage"><div class="sigil">${emblem("arena")}</div>${badge(ranked ? "Ranked · 5 vs 5" : state.mode === "bots" ? "VS Bots" : "Casual PvP")}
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
  hero: ["Amber · Warrior", 68],
  minion: ["Melee minion", 42],
  structure: ["Outer tower", 87],
  neutral: ["Neutral monster", 54],
};
// An in-match snapshot. All map elements are illustrative, never server or player data.
function sceneMap(shard) {
  const paths = shard
    ? "M10 90 90 10"
    : "M11 87Q9 7 22 10H85Q94 10 91 28L89 80Q89 90 78 90H20ZM12 88 88 12";
  const structures = shard
    ? [
        [22, 78],
        [34, 66],
      ]
    : [
        [12, 62],
        [12, 41],
        [12, 22],
        [26, 74],
        [38, 62],
        [37, 89],
        [57, 89],
        [76, 89],
      ];
  const islands =
    "M18 67V36l13 8 3 6-2 5Zm0-43 16 11-10 1Zm25-9 22 1-12 10-9-3ZM38 85l13-16 5 8 12 5-8 3Zm38-10-9-5 3-10 14-14v22ZM56 61l6-6 4 6-4 9Z";
  return `<svg class="minimap" viewBox="0 0 100 100" aria-hidden="true">
    <rect x="1" y="1" width="98" height="98" fill="#081b28" stroke="#ad985e"/>
    <defs>
      <pattern id="grove" width="7" height="7" patternUnits="userSpaceOnUse">
        <rect width="7" height="7" fill="#12393d"/>
        <path fill="#1f5450" d="M1 6 4 1 7 6Z"/>
      </pattern>
    </defs>
    <path fill="url(#grove)" stroke="#236061" d="${islands}"/>
    <path fill="url(#grove)" stroke="#236061" transform="rotate(180 50 50)" d="${islands}"/>
    <path d="M4 6Q31 16 42 41T76 73L97 94" fill="none" stroke="#1586a0" stroke-width="6" opacity=".62"/>
    <path d="${paths}" fill="none" stroke="#ac8a4c" stroke-width="3.2" stroke-linejoin="round"/>
    <path d="${paths}" fill="none" stroke="#d5bd7c" stroke-width="1" opacity=".63"/>
    ${["#40efbe", "#66acff"]
      .map(
        (tone, i) => `<g fill="${tone}" stroke="#052235" stroke-width=".9"
      transform="rotate(${i * 180} 50 50)"><path d="M12 81l7 7-7 7-7-7Z"/><path d="M12 85l3 3-3 3-3-3Z" fill="#efffff"/>
      ${structures.map(([x, y]) => `<rect x="${x - 2.2}" y="${y - 2.2}" width="4.4" height="4.4" rx=".8"/>`).join("")}
      ${(shard
        ? [
            [39, 61],
            [35, 64],
          ]
        : [
            [13, 30],
            [42, 87],
            [31, 57],
            [72, 87],
          ]
      )
        .map(([x, y]) => `<circle cx="${x}" cy="${y}" r="3.2"/>`)
        .join("")}</g>`,
      )
      .join("")}
    <path d="M33 40l2 2-2 2-2-2Zm29 19 2 2-2 2-2-2Z" fill="#ffd76f"/>
    <circle cx="46" cy="54" r="11" stroke="#fffbd8" stroke-width=".6" fill="#ffe99240"/>
    <path d="M41 52l12-5-6 12-1-5Z" fill="#fff294" stroke="#5b4510" stroke-width="1"/>
  </svg>`;
}

function laneWave() {
  // Same silhouette, team colour and facing direction as the two sides of the lane.
  const positions = [
    [239, 220, 92],
    [278, 266, 75],
    [405, 240, 54],
    [390, 109, 68],
    [536, 113, 90],
    [503, 197, 42],
  ];
  return positions
    .map(
      (
        [x, y, hp],
        i,
      ) => `<div aria-hidden="true" class="lane-unit ${i >= 3 ? "blue" : ""}" style="left:${x}px;top:${y}px">
    <span style="--value:${hp}%"></span>
    <svg viewBox="0 0 40 40">
      <defs>
        <linearGradient id="cloth-${i}" x2="80%" y2="40%">
          <stop stop-color="#f5fcf1"/><stop offset=".43" stop-color="currentColor"/>
          <stop offset="1" stop-color="#17233a"/>
        </linearGradient>
        <linearGradient id="steel-${i}" x2="42%" y2="100%">
          <stop stop-color="#fffffe"/><stop offset=".48" stop-color="#fce6c1"/>
          <stop offset=".5" stop-color="#8c8c96"/><stop offset="1" stop-color="#444973"/>
        </linearGradient>
      </defs>
      <g stroke="#1a293c" stroke-width=".5">
        <path d="M7 27h18v10h-7l-2-6-3 6H7Z" fill="#243348"/>
        <path d="M12 12 4 30l15 4 9-6-6-15Z" fill="url(#cloth-${i})"/>
        <path d="M10 14 15 24l9-4-3 10-13-2Z" fill="#04122965" stroke="none"/>
        <path d="M5 15 10 6l7-4 7 3 5 10-10 8Z" fill="url(#steel-${i})"/>
        <path d="M8 12 10 6l7-4 6 4Z" fill="#faf3cf" stroke="none"/>
        <path d="M13 14l8-5 7 4-2 5-5 3Z" fill="#0d1d36"/>
        <path d="M12 5 13 1l7-1 2 7-4 8-3-5Z" fill="url(#cloth-${i})"/>
        <path d="M18 15h2v3h-2Zm6-2h2v3h-2Z" fill="#ffd364" stroke="none"/>
        <path d="M28 22 34 7l4-3-1 6-6 13Z" fill="#fffbd4"/>
        <path d="M29 23 26 20l6 2-5 8-2-1Z" fill="#f3c069"/>
        <path d="M6 19 17 23 16 32 9 35 3 30 2 23Z" fill="#ffe199"/>
        <path d="M6 21 15 24 14 30 9 33 5 29 4 24Z" fill="url(#cloth-${i})"/>
        <path d="M9 24 12 27 9 30 7 27Z" fill="#ffe5a7" stroke="none"/>
      </g>
    </svg>
  </div>`,
    )
    .join("");
}
function arcBolt() {
  return `<svg class="spark-trail" viewBox="0 0 142 80" aria-hidden="true">
    <defs>
      <linearGradient id="arc-light">
        <stop stop-color="#6748ff" stop-opacity=".12"/><stop offset=".55" stop-color="#ac6cff"/>
        <stop offset="1" stop-color="#effbff"/>
      </linearGradient>
      <radialGradient id="spell-core">
        <stop stop-color="#fff"/><stop offset=".18" stop-color="#bcfaff"/>
        <stop offset=".42" stop-color="#8770ff"/><stop offset="1" stop-color="#641ff1" stop-opacity="0"/>
      </radialGradient>
    </defs>
    <g fill="none" stroke-linecap="round">
      <path d="M5 53Q48 64 82 34L109 23" stroke="#5426e8a3" stroke-width="10"/>
      <path d="M0 50Q53 63 81 32L111 22" stroke="url(#arc-light)" stroke-width="6"/>
      <path d="M5 49Q37 40 61 47T111 23M9 57Q57 61 64 46T111 20" stroke="#bd93ff" stroke-width="2"/>
      <path d="M6 48Q49 64 70 42L89 37 85 32 110 23" stroke="white" stroke-width="1.7"/>
      <path d="M37 58 56 53 51 49M95 29l6-9 9 2 3-10" stroke="#7efcff"/>
    </g>
    <circle cx="110" cy="23" r="25" fill="url(#spell-core)"/>
    <path fill="#e5feff" d="M70 38l35-17-7-13 11 10 6-15-2 15 20-6-18 11 10 10-14-6-7 19 1-17Z"/>
    <path fill="white" d="M51 37l3-1 1-5 1 4 4 1-4 1-2 5-1-4Zm24 18 3-3 2-7 1 7 5 2-5 1-2 6-1-5Zm13-41 1 5 4 1-4 1-2 4-1-4-3-1 4-1Z"/>
  </svg>`;
}
function overhead(name, level, health, enemy = false) {
  return `<div class="nameplate"><span>${name}</span><b>${level}</b>
    <i class="hp" style="--value:${health}%"></i>${enemy ? "" : '<i class="mana"></i>'}</div>`;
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
  const allies = greenRoster()
    .filter(([name]) => name !== "Practice 1")
    .map(([, key]) => key);
  const skills = h.skills
    .map(([name], i) =>
      btn(
        "ability/" + i,
        name,
        `<i style="background-image:url('${assets["skills" + h.atlas]}');background-size:400% ${h.rows * 100}%; background-position:${(i * 100) / 3}% ${(h.row * 100) / Math.max(1, h.rows - 1)}%"></i><b>${Math.round(h.mana[i])}</b>`,
        "cast c" + i,
      ),
    )
    .join("");
  const skill = state.activeSkill || 0;
  const recall = id === "offline-target" ? "At base" : "Recall";
  const inLane = !first && !dead;
  game.innerHTML = `<div class="scene field-view ${shard ? "bridge" : ""} ${dead ? "dead" : ""}">
    <div class="terrain"></div>
    ${inLane ? laneWave() : ""}
    ${inLane ? `<div class="rival ${target === "hero" ? "aimed" : ""}">${overhead("Amber", 11, 68, true)}${figure("warrior", "field-hero")}</div>` : ""}
    <div class="character">${overhead(local ? "Practice 1" : "Northstar", 6, fight ? 51 : 84)}${figure(hero, "field-hero")}</div>
    ${inLane && hero === "mage" ? arcBolt() : ""}
    <div class="hud-map">${sceneMap(shard)}${btn("go/shop", "Shop, " + state.gold + " gold", emblem("coin") + state.gold, "choice")}</div>
    <div class="allies">${allies.map((x, i) => `<span style="--hp:${[86, 61, 94, 77][i]}%">${portrait(x, 27)}</span>`).join("")}</div>
    <div class="hud-nav">${hit("go/" + (local ? "offline-game-menu" : "match-menu"), "menu", "Menu")}${hit("go/" + (local ? "offline-local-chat" : "chat"), "chat", "Chat")}${hit("go/reaction-wheel", "face", "Reaction")}${hit("go/hud-help", "info", "Controls guide")}</div>
    ${btn(
      "go/" + (shard ? "shard-score" : "scoreboard"),
      "Match score",
      `<span class="kills"><b>${first ? 0 : 2}</b>${emblem("swords")}<b>${first ? 0 : 1}</b></span>
       <time>${clock}</time><span class="kda">0 / 0 / 0</span>${icon("score")}`,
      "score-ribbon",
    )}
    ${target ? `<div class="locked-target">${targets[target][0]}${progress(targets[target][1])}</div>` : ""}
    ${id === "reaction-bubble" ? btn("go/" + state.hud, "Dismiss reaction", state.reaction, "bubble") : ""}
    ${id === "hud-shop-closed" ? `<div class="bought">${state.bag.length || 1} item equipped</div>` : ""}
    ${btn("go/hud-lane-fight", "Move into lane", `<i>${emblem("star")}</i>`, "joystick")}
    <div class="utility-casts">
      ${btn("go/" + (id === "offline-target" ? "shop" : state.online ? "shop-away" : "offline-target"), recall, emblem("recall") + recall, "recall")}
      ${hit("go/target-neutral", "target", "Neutral target")}
      ${btn("movement/haste", "Haste", emblem("haste"), "haste")}
      ${btn("movement/dash", "Dash", emblem("dash"), "dash")}
    </div>
    ${skills}${btn("go/target-hero", "Attack hero", emblem("sword"), "attack")}
    ${btn("go/target-structure", "Target structure", emblem("tower"), "tower-btn")}
    ${btn("go/target-minion", "Target minion", emblem("minion"), "minion-btn")}
    ${first ? '<div class="objective practice-coach">Game menu · Controls guide</div>' : ""}
    ${id === "offline-practice" ? '<div class="objective practice-coach">Drag to move · Hold Attack to fight</div>' : ""}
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
      const shortfall = item.cost - state.gold;
      const advice = !own && !away && shortfall > 0 ? `<em>Need ${shortfall} more gold</em>` : "";
      return btn(
        "buy/" + i,
        item.name,
        `${itemIcon(i)}<span><b>${item.name}</b><small>${item.description}</small></span><strong>${own ? "Owned" : item.cost + "g"}${advice}</strong>`,
        "product" + (own ? " owned" : ""),
        own || away ? "disabled" : "",
      );
    })
    .join("");
  frame(
    "Sanctuary shop",
    `<div class="shop-layout"><div class="products scroll">${products}</div><aside class="surface inventory">${badge("Equipment")}<h2>${emblem("coin")}${state.gold} gold</h2>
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
    `<div class="comms"><div class="compose"><input id="chat" maxlength="160" placeholder="Message your team…" aria-label="Sample message">${actionButton("send", "Send", true)}${hit("go/" + state.hud, "x", "Close chat")}</div>
 <header>${badge(local ? "Local chat" : state.channel + " chat")}
 ${actions(...["Team", "Match"].map((c) => actionButton("channel/" + c, c, c === state.channel)), link("reaction-wheel", "React"))}
 </header><div class="scroll"><p>${local ? "Practice 1　♥" : "Zephyr　Group near the tower."}</p>${state.messages
   .filter((m) => m.channel === state.channel)
   .map((m) => `<p>You　${esc(m.text)}</p>`)
   .join("")}</div>
</div>`,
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
  const recap = empty || interrupted
    ? `<p>${empty ? "Waiting for match details." : "This match ended early. No rating change."}</p>`
    : `<div class="settlement">${teamTables()}</div>
       <div class="summary"><b>${lost ? "Blue" : "Green"} destroyed the enemy base</b><span>13:52</span>
       <span>${saved ? "+18 rating" : state.online ? "Match complete" : "Local practice"}</span></div>`;
  game.innerHTML = `<div class="scene outcome ${lost ? "lost" : ""}"><section>
    <h1>${title}</h1>
    ${recap}
    ${actions(link("home", "Back to menu"), saved ? link("career-result", "Breakdown") : "", link(state.online ? "searching" : state.scoreSize === 3 ? "shard-picker" : "offline-hero-picker", "Play again", true))}
    </section></div>`;
}
function matchAction(key, arg) {
  if (key === "invite" || key === "remove" || key === "fillSeat") {
    const player = key === "fillSeat" ? onlineNames.findIndex((_, i) => !state.party.includes(i)) : Number(arg);
    game.querySelector(".toast")?.remove();
    if (key === "remove") state.party = state.party.filter(i => i !== player);
    else if (state.party.length >= 4) showNotice("Party full");
    else if (!state.party.includes(player)) state.party.push(player);
    updateParty();
  } else if (key === "cycleLane") {
    const lanes = Object.keys(roles).slice(1);
    state.lane = lanes[(lanes.indexOf(state.lane) + 1) % lanes.length];
    draw();
  } else if (key === "tip") {
    state.tip = (state.tip + (arg === "next" ? 1 : tips.length - 1)) % tips.length;
    draw();
  } else if (key === "movement") {
    // Local feedback only. No simulated cooldown is written to the character.
    const flash = document.createElement("span");
    flash.className = "move-feedback " + arg;
    flash.textContent = arg === "dash" ? "Dash" : "Haste";
    flash.role = "status";
    $(".move-feedback")?.remove();
    $(".character").append(flash);
    setTimeout(() => flash.remove(), 850);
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
