// The canvas remains the real Bevy renderer. Only the touch controls live here.
window.addEventListener("TrunkApplicationStarted", ({ detail: { wasm } }) => {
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
  setInterval(() => {
    const t = stat(2),
      state = stat(4);
    const line = ["", "Paused", "Victory", "Defeat"][state] || classes[stat(3)];
    text(
      el("score"),
      line +
        "   ·   " +
        stat(0) +
        " – " +
        stat(1) +
        "   ·   " +
        Math.floor(t / 60) +
        ":" +
        String(t % 60).padStart(2, "0") +
        "\nLv " +
        stat(12) +
        "   HP " +
        stat(5) +
        "/" +
        stat(6) +
        "   MP " +
        stat(7),
    );
    text(el("pause"), state === 1 ? "▶" : "Ⅱ");
    el("pause").setAttribute("aria-label", state === 1 ? "Resume" : "Pause");
    buttons.slice(0, 4).forEach((b, i) => {
      const cd = stat(i + 8);
      text(b, cd ? cd + "s" : "QWER"[i]);
      b.classList.toggle("cooling", cd > 0);
    });
  }, 100);
});
