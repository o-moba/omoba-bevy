// The canvas remains the real Bevy renderer. Only the touch controls live here.
window.addEventListener("TrunkApplicationStarted", ({ detail: { wasm } }) => {
  if (new URLSearchParams(location.search).get("mode") === "explore") return;
  if (!navigator.maxTouchPoints && !matchMedia("(pointer:coarse)").matches)
    return;
  const el = (id) => document.getElementById(id);
  const stick = el("stick"),
    sheet = el("sheet"),
    hero = el("hero");
  const classes = [
    "Dawnweaver",
    "Wildspark",
    "Cinderforge",
    "Edgeweaver",
    "Stormfist",
    "Veilstalker",
    "Emberveil",
  ];
  const stat = wasm.omoba_touch_stat,
    button = wasm.omoba_touch_button;
  const buttons = [...document.querySelectorAll("[data-key]")];
  let pointer = null;
  function release() {
    pointer = null;
    stick.firstElementChild.style.transform = "";
    wasm.omoba_touch_stick(0, 0);
    button(8, false);
    for (const b of buttons) b.classList.remove("active");
  }
  el("controls").hidden = false;
  el("install").hidden =
    navigator.standalone || matchMedia("(display-mode: standalone)").matches;
  release();
  function move(e) {
    if (e.pointerId !== pointer) return;
    const r = stick.getBoundingClientRect();
    const x = e.clientX - r.left - r.width / 2,
      y = e.clientY - r.top - r.height / 2;
    const length = Math.hypot(x, y);
    const scale = Math.min(1, (r.width * 0.3) / Math.max(length, 1));
    stick.firstElementChild.style.transform =
      "translate(" + x * scale + "px," + y * scale + "px)";
    wasm.omoba_touch_stick(length > 6 ? x : 0, length > 6 ? -y : 0);
  }
  stick.onpointerdown = (e) => {
    if (pointer !== null) return;
    pointer = e.pointerId;
    stick.setPointerCapture(pointer);
    move(e);
  };
  stick.onpointermove = move;
  stick.onlostpointercapture =
    stick.onpointercancel =
    stick.onpointerup =
      (e) => {
        if (pointer === e.pointerId) {
          pointer = null;
          stick.firstElementChild.style.transform = "";
          wasm.omoba_touch_stick(0, 0);
        }
      };
  el("field").onpointerdown = (e) =>
    wasm.omoba_touch_target(e.clientX / innerWidth, e.clientY / innerHeight);
  for (const b of buttons) {
    const key = Number(b.dataset.key);
    b.onpointerdown = (e) => {
      b.setPointerCapture(e.pointerId);
      b.classList.add("active");
      button(key, true);
    };
    b.onlostpointercapture =
      b.onpointercancel =
      b.onpointerup =
        () => {
          b.classList.remove("active");
          button(key, false);
        };
  }
  const pause = () => button(6, true);
  el("pause").onclick = pause;
  for (const [i, name] of classes.entries())
    hero.add(new Option(name, String(i)));
  el("menu").onclick = () => {
    release();
    if (stat(4) !== 1) pause();
    hero.selectedIndex = stat(3);
    sheet.hidden = false;
  };
  el("start").onclick = () => {
    button(9 + hero.selectedIndex, true);
    sheet.hidden = true;
  };
  el("close").onclick = () => {
    if (stat(4) === 1) pause();
    sheet.hidden = true;
  };
  window.addEventListener("blur", release);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      release();
      if (stat(4) === 0) pause();
    }
  });
  function text(el, value) {
    if (el.textContent !== value) el.textContent = value;
  }
  const mini = el("radar").getContext("2d");
  function radar() {
    mini.fillStyle = "#092526";
    mini.fillRect(0, 0, 232, 232);
    mini.strokeStyle = "#20505c";
    mini.lineWidth = 18;
    mini.beginPath();
    mini.moveTo(0, 0);
    mini.lineTo(232, 232);
    mini.stroke();
    mini.strokeStyle = "#82744a";
    mini.lineWidth = 6;
    mini.strokeRect(25, 25, 182, 182);
    mini.beginPath();
    mini.moveTo(25, 207);
    mini.lineTo(207, 25);
    mini.stroke();
    for (let i = 18; i < 32; i++) {
      const dot = stat(i);
      if (!dot) continue;
      const x = (dot & 1023) * 0.232,
        y = ((dot >> 10) & 1023) * 0.232,
        team = dot >> 20;
      mini.beginPath();
      mini.arc(x, y, team === 3 ? 10 : 6, 0, Math.PI * 2);
      mini.fillStyle = ["", "#52f6b6", "#77baff", "#ffe194"][team];
      mini.fill();
      mini.lineWidth = 2;
      mini.strokeStyle = "#081d23";
      mini.stroke();
    }
  }
  let previous = -1;
  function skin(id) {
    const row = id < 2 ? id : id - 2;
    const rows = id < 2 ? 2 : 9;
    el("portrait").style.backgroundImage =
      "url(./assets/hud/" + classes[id].toLowerCase() + ".jpg)";
    buttons.slice(0, 4).forEach((b, i) => {
      const ability = window.omobaSkills[id][i];
      b.style.backgroundImage =
        "url(./assets/hud/" + (id < 2 ? "standard" : "roster") + "-skills.png)";
      b.style.backgroundSize = "400% " + rows * 100 + "%";
      b.style.backgroundPosition =
        (i * 100) / 3 + "% " + (row * 100) / (rows - 1) + "%";
      b.setAttribute("aria-label", ability.name);
      b.dataset.cost = String(ability.cost);
    });
  }
  setInterval(() => {
    const id = stat(3),
      t = stat(2),
      state = stat(4);
    if (previous !== id) {
      skin(id);
      previous = id;
    }
    radar();
    text(el("level"), String(stat(12)));
    for (const [name, k, m] of [
      ["health", 5, 6],
      ["mana", 7, 13],
    ]) {
      el(name).style.setProperty(
        "--fill",
        (100 * stat(k)) / Math.max(1, stat(m)) + "%",
      );
    }
    text(el("health").firstElementChild, stat(5) + " / " + stat(6));
    text(el("score").firstElementChild, stat(0) + " : " + stat(1));
    text(
      el("score").lastElementChild,
      ["", "Paused", "Victory", "Defeat"][state] ||
        Math.floor(t / 60) + ":" + String(t % 60).padStart(2, "0"),
    );
    text(el("pause"), state === 1 ? "▶" : "Ⅱ");
    el("pause").setAttribute("aria-label", state === 1 ? "Resume" : "Pause");
    for (const b of buttons) {
      const idx = Number(b.dataset.key);
      const slot = idx < 4 ? idx + 8 : { 4: 14, 5: 15, 16: 16 }[idx];
      const cd = slot ? stat(slot) : 0;
      text(b, cd ? String(cd) : "");
      b.classList.toggle("cooling", cd > 0);
    }
  }, 100);
});
