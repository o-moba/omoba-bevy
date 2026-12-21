// Optional read-only map feed. Standalone offline practice never opens it.
window.addEventListener("TrunkApplicationStarted", ({ detail: { wasm } }) => {
  const params = new URLSearchParams(location.search);
  const tour = params.get("mode") === "explore";
  if (!tour && params.get("map") !== "live") return;
  const embedded = tour && window.parent !== window && params.get("editor") === "1";
  let snapshot = null, generation = 0;
  let preview = tour && params.get("draft") === "1";
  const slots = new Map(),
    presets = new Map(),
    requested = new Map();
  let missing = false;
  const ru = params.get("lang") === "ru";
  const text = (en, localized) => (ru ? localized : en);
  const canvas = document.getElementById("game");
  const active = new Map(),
    installed = new Map();
  const fingerprint = (id) =>
    Array.from(new TextEncoder().encode(id)).reduce(
      (hash, c) => Math.imul(hash ^ c, 16777619),
      2166136261
    );
  const keys = new Set();
  let sites = [],
    selected = 0,
    point = 0,
    revision = 0,
    lastSuccess = 0,
    stale = false,
    refreshing = false;
  let x = 0,
    z = 0,
    zoom = embedded ? 0.55 : 0.82,
    mx = 0,
    mz = 0;
  const clamp = (value, limit) => Math.min(limit, Math.max(-limit, value));
  const camera = () => wasm.omoba_map_camera(x, z, zoom, mx, mz);
  const root = document.createElement("section");
  const el = (id) => root.querySelector("#tour-" + id);
  const set = (id, value) => {
    const node = el(id);
    if (node.textContent !== value) node.textContent = value;
  };
  // Only names from the compiled catalog and approved library digests can become models.
  // Never read a URL, mesh or author identity from a saved draft.
  function readDraft(input) {
    let doc;
    try {
      const raw = embedded ? input : localStorage.getItem("omoba:creator-map:draft:v1");
      if (!raw || raw.length > 512 * 1024) throw Error();
      doc = JSON.parse(raw);
      if (
        ![1, 2].includes(doc?.schemaVersion) ||
        doc.geometryId !== "verdant-confluence-compact-v2" ||
        !Array.isArray(doc.selections) ||
        doc.selections.length > 1024
      )
        throw Error();
    } catch {
      missing = true;
      return;
    }
    const unique = new Map();
    for (const choice of doc.selections) {
      const index = sites.findIndex((s) => s.id === choice?.requirementId),
        site = sites[index];
      if (!site) continue;
      const instance = choice.instanceKey;
      if (
        instance !== undefined &&
        (!instance || !site.points.some((p) => p[2] === instance))
      )
        continue;
      const key = instance || site.id;
      if (
        doc.schemaVersion === 1 &&
        (instance !== undefined || choice.preset !== undefined)
      )
        continue;
      if (site.kind === "butterfly") {
        const style = ["jade", "amber", "sky", "rose"].indexOf(choice.preset);
        if (style >= 0) slots.set(key, style);
        continue;
      }
      const preset = sites.findIndex(
        (s) => s.id === choice.preset && s.kind === site.kind
      );
      const digest = choice.sha256;
      if (
        preset < 0 &&
        (typeof digest !== "string" || !/^[0-9a-f]{64}$/.test(digest))
      )
        continue;
      const identity = site.id + ":" + (preset < 0 ? digest : preset);
      if (preset < 0 && !unique.has(identity) && requested.size >= 16) {
        missing = true;
        continue;
      }
      const slot = unique.get(identity) ?? 64 + unique.size;
      if (
        !wasm.omoba_map_choice(
          index,
          instance ? fingerprint(instance) : 0,
          slot,
          Math.max(preset, 0)
        )
      )
        continue;
      unique.set(identity, slot);
      slots.set(key, slot);
      if (preset >= 0)
        presets.set(slot, { name: label(sites[preset]), credit: "" });
      else requested.set(slot, { id: site.id, digest });
    }
    for (const site of sites.filter((s) => s.kind === "butterfly"))
      site.points.forEach((p, i) =>
        wasm.omoba_map_wings(i, slots.get(p[2]) ?? slots.get(site.id) ?? 0)
      );
  }
  async function resolveChoices(next) {
    const choices = new Map(requested);
    const groups = new Set([...choices.values()].map((v) => v.id));
    const absent = new Set(choices.keys());
    async function resolve(id) {
      let offset = 0;
      for (let page = 0; page < 8; page++) {
        const url = new URLSearchParams({
          requirement: id,
          offset: String(offset),
        });
        const response = await fetch("/api/creator-map/library?" + url, {
          credentials: "omit",
          cache: "no-store",
          redirect: "error",
          signal: AbortSignal.timeout(5000),
        });
        if (!response.ok) return;
        const data = await response.json();
        for (const [slot, choice] of choices) {
          if (choice.id !== id) continue;
          const item = data.items.find((m) => m.sha256 === choice.digest);
          if (
            item &&
            Number.isSafeInteger(item.sizeBytes) &&
            item.sizeBytes >= 28 &&
            item.sizeBytes <= 8388608
          ) {
            next.set(slot, item);
            absent.delete(slot);
          }
        }
        if (
          !Number.isInteger(data.nextOffset) ||
          ![...absent].some((slot) => choices.get(slot).id === id)
        )
          return;
        offset = data.nextOffset;
      }
    }
    await Promise.allSettled([...groups].map(resolve));
    return absent.size > 0;
  }
  function display() {
    if (!tour || !sites.length) return;
    const site = sites[selected],
      instance = site.points[point][2],
      slot = slots.get(instance) ?? slots.get(site.id) ?? selected,
      butterfly = site.kind === "butterfly",
      item = butterfly ? null : presets.get(slot) ?? active.get(slot);
    const applied =
      item &&
      wasm.omoba_map_visible(slot, fingerprint(instance)) &&
      (presets.has(slot) || installed.get(slot) === item.sha256);
    const current = applied ? item : null;
    set(
      "status",
      preview
        ? missing
          ? text(
              "Draft · some models unavailable",
              "Черновик · часть моделей недоступна"
            )
          : text("Private draft", "Личный черновик")
        : stale
        ? text("Offline · built-in map", "Нет связи · базовая карта")
        : text("Shared map · v", "Общая карта · v") + revision
    );
    set(
      "type",
      butterfly
        ? text("Healing pickup", "Источник лечения")
        : presets.has(slot) && current
        ? text("Draft model", "Модель черновика")
        : current
        ? text("Community model", "Модель сообщества")
        : text("Original model", "Базовая модель")
    );
    set("name", current?.name || label(site));
    if (embedded) {
      const info = current
        ? [current.name, current.credit].filter(Boolean).join(" · ")
        : item
        ? text("Checking model…", "Проверяем модель…")
        : label(site);
      set("summary", info);
    }
    if (butterfly) set("name", label(site) + " · " + (point + 1));
    set(
      "author",
      current?.author ? "@" + current.author : current?.credit || "OMOBA"
    );
    el("description").hidden =
      !item || Boolean(current && !current.description);
    set(
      "description",
      current?.description ||
        (!current && item
          ? text("Waiting for a compatible model", "Ожидаем совместимую модель")
          : label(site))
    );
    set(
      "license",
      current
        ? [current.credit, current.license].filter(Boolean).join(" · ")
        : ""
    );
    el("profile").hidden = !current?.profile;
    if (current?.profile) el("profile").href = current.profile;
    else el("profile").removeAttribute("href");
    const back = new URLSearchParams({ target: site.id });
    if (site.points.length > 1) back.set("instance", site.points[point][2]);
    el("editor").href = "/creators/map?" + back;
    el("sites").value = String(selected);
    el("count").hidden = site.points.length < 2;
    set("count", point + 1 + " / " + site.points.length + " →");
  }
  function label(site) {
    if (site.id === "verdant.map.lantern-green")
      return text("Calyx Lantern", "Фонарь Calyx");
    return ((ru && site.nameRu) || site.name).replace(/\b[a-z]/g, (c) =>
      c.toUpperCase()
    );
  }
  function choose(index, placement = 0) {
    if (!sites[index]?.points[placement]) return;
    const tall = ["tree", "tower", "nexus"].includes(sites[index].kind);
    if (embedded && sites[selected]?.kind !== sites[index].kind)
      zoom = tall ? 0.87 : sites[index].kind === "butterfly" ? 0.38 : 0.55;
    selected = index;
    point = placement;
    [mx, mz] = sites[index].points[placement];
    // Raise tall silhouettes in the frame without moving the ground marker.
    x = embedded && tall ? clamp(mx + 3.5, 87) : mx;
    z = mz;
    camera();
    display();
  }
  function filterSites() {
    const kind = el("category").value;
    const options = el("sites");
    options.replaceChildren();
    sites.forEach((site, i) => {
      if (!kind || kind === site.kind)
        options.add(new Option(label(site), String(i)));
    });
    if (kind && sites[selected]?.kind !== kind) choose(Number(options.value));
    else display();
  }
  function pick(e) {
    const rect = canvas.getBoundingClientRect();
    let best = 30,
      hit;
    const kind = el("category").value;
    sites.forEach(
      (site, i) =>
        (!kind || site.kind === kind) &&
        site.points.forEach(([px, pz], p) => {
          const height =
            { tower: 5, nexus: 5, tree: 4, rock: 1.8 }[site.kind] || 1.4;
          const screen = (y, axis) => wasm.omoba_map_project(px, y, pz, axis);
          const u = (e.clientX - rect.left) / rect.width,
            v = (e.clientY - rect.top) / rect.height;
          const a = screen(0, 1),
            b = screen(height, 1);
          const distance = Math.hypot(
            (u - screen(height / 2, 0)) * rect.width,
            (v - Math.min(Math.max(a, b), Math.max(Math.min(a, b), v))) *
              rect.height
          );
          if (distance < best) {
            best = distance;
            hit = [i, p];
          }
        })
    );
    if (hit) {
      choose(...hit);
      if (embedded) {
        const site = sites[selected];
        parent.postMessage({
          type: "omoba-map-pick",
          target: site.id,
          instance: site.points[point][2],
        }, location.origin);
      }
    }
  }
  function controls() {
    root.id = "tour";
    document.title = "Verdant Confluence · OMOBA";
    canvas.setAttribute(
      "aria-label",
      text("Explore Verdant Confluence", "Исследовать карту")
    );
    canvas.style.touchAction = "none";
    root.innerHTML = `<header><a href="/creators/map" aria-label="${text(
      "Back to editor",
      "К редактору"
    )}">←</a>
      <div><b>Verdant Confluence</b><small id="tour-status">${text(
        "Connecting…",
        "Подключение…"
      )}</small><span id="tour-summary"></span></div></header>
      <aside hidden><small id="tour-type"></small><h2 id="tour-name"></h2>
      <div id="tour-author"></div><p id="tour-description"></p><p id="tour-license"></p>
      <a id="tour-profile" rel="noopener noreferrer" target="_blank" hidden>${text(
        "Artist on Ekza Hub",
        "Автор в Ekza Hub"
      )} ↗</a>
      <select id="tour-category" aria-label="${text(
        "Category",
        "Категория"
      )}"></select>
      <select id="tour-sites" aria-label="${text("Object", "Объект")}"></select>
      <button id="tour-count"></button><a id="tour-editor">${text(
        "Open in editor",
        "Открыть в редакторе"
      )} →</a></aside>
      <div class="guide">${text(
        "Drag or use WASD to move · Select an object",
        "Двигайтесь мышью или WASD · Выберите объект"
      )}</div>
      <nav><button id="tour-out" aria-label="${text(
        "Zoom out",
        "Отдалить"
      )}">−</button><button id="tour-in" aria-label="${text(
      "Zoom in",
      "Приблизить"
    )}">+</button>
      <button id="tour-focus">${text("Recenter", "К объекту")}</button></nav>`;
    if (embedded) root.classList.add("embedded");
    document.body.append(root);
    let drag = null;
    canvas.addEventListener("pointerdown", (e) => {
      if (!e.isPrimary) return;
      drag = { x: e.clientX, y: e.clientY, fromX: x, fromZ: z };
      canvas.setPointerCapture(e.pointerId);
    });
    canvas.addEventListener("pointermove", (e) => {
      if (!drag || !e.isPrimary) return;
      const factor = (zoom * 26) / canvas.clientHeight;
      z = clamp(drag.fromZ - (e.clientX - drag.x) * factor, 87);
      x = clamp(drag.fromX + (e.clientY - drag.y) * factor * 1.3, 87);
    });
    canvas.addEventListener("pointerup", (e) => {
      if (!drag || !e.isPrimary) return;
      if (Math.hypot(drag.x - e.clientX, drag.y - e.clientY) < 7) pick(e);
      drag = null;
    });
    canvas.addEventListener("pointercancel", () => (drag = null));
    const scale = (by) => (zoom = Math.max(0.35, Math.min(2.5, zoom * by)));
    canvas.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        scale(e.deltaY > 0 ? 1.12 : 0.89);
      },
      { passive: false }
    );
    el("out").onclick = () => scale(1.25);
    el("in").onclick = () => scale(0.8);
    el("focus").onclick = () => choose(selected, point);
    el("sites").onchange = (e) => choose(Number(e.target.value));
    el("count").onclick = () =>
      choose(selected, (point + 1) % sites[selected].points.length);
    window.addEventListener("keydown", (e) => {
      if (e.target !== el("sites") && e.target !== el("category"))
        keys.add(e.code);
    });
    window.addEventListener("keyup", (e) => keys.delete(e.code));
    window.addEventListener("blur", () => keys.clear());
    let last = performance.now();
    function move(now) {
      const step = Math.min(0.08, (now - last) / 1000) * 20 * zoom;
      last = now;
      const held = (a, b) => Number(keys.has(a) || keys.has(b));
      x = clamp(
        x + step * (held("KeyW", "ArrowUp") - held("KeyS", "ArrowDown")),
        87
      );
      z = clamp(
        z + step * (held("KeyD", "ArrowRight") - held("KeyA", "ArrowLeft")),
        87
      );
      camera();
      requestAnimationFrame(move);
    }
    camera();
    requestAnimationFrame(move);
  }
  if (tour) controls();

  // The editor sends only a catalog selection and a serialized private draft.
  // Model URLs and credits still come from the approved same-origin API.
  function connectEditor() {
    window.addEventListener("message", (event) => {
      if (event.source !== parent || event.origin !== location.origin) return;
      const msg = event.data;
      if (msg?.type !== "omoba-map-preview") return;
      const i = sites.findIndex((site) => site.id === msg.target);
      if (i < 0) return;
      const p = msg.instance === null ? 0 :
        sites[i].points.findIndex((entry) => entry[2] === msg.instance);
      if (p < 0 || (msg.draft !== null &&
        (typeof msg.draft !== "string" || msg.draft.length > 512 * 1024))) return;
      el("category").value = msg.category === sites[i].kind ? msg.category : "";
      if (i !== selected || p !== point) choose(i, p);
      if (msg.draft === snapshot) return;
      snapshot = msg.draft;
      generation++;
      preview = snapshot !== null;
      missing = false;
      wasm.omoba_map_reset_draft();
      slots.clear();
      presets.clear();
      requested.clear();
      for (const slot of active.keys()) if (slot >= 64) active.delete(slot);
      for (const slot of installed.keys()) if (slot >= 64) installed.delete(slot);
      if (preview) readDraft(snapshot);
      display();
      if (requested.size) refresh();
    });
    parent.postMessage({ type: "omoba-map-ready" }, location.origin);
  }

  function unload(index) {
    installed.delete(index);
    wasm.omoba_map_apply(index, false);
  }
  async function load(index, item) {
    const response = await fetch(item.modelUrl, {
      credentials: "omit",
      referrerPolicy: "no-referrer",
      redirect: "error",
      signal: AbortSignal.timeout(12000),
    });
    if (!response.ok || !response.body) return;
    const reader = response.body.getReader(),
      bytes = new Uint8Array(item.sizeBytes);
    let offset = 0;
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      if (offset + value.length > bytes.length) {
        await reader.cancel();
        return;
      }
      bytes.set(value, offset);
      offset += value.length;
    }
    if (offset !== item.sizeBytes) return;
    const digest = Array.from(
      new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
      (v) => v.toString(16).padStart(2, "0")
    ).join("");
    if (digest !== item.sha256 || active.get(index)?.sha256 !== digest) return;
    if (index >= 64 && active.get(index) !== item) return;
    const ptr = wasm.omoba_map_buffer(bytes.length);
    if (!ptr) return;
    new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
    if (wasm.omoba_map_apply(index, true)) installed.set(index, digest);
  }
  function clearExpired() {
    if (!lastSuccess || performance.now() - lastSuccess <= 90000) return;
    stale = true;
    active.clear();
    for (const index of installed.keys()) unload(index);
  }
  let queue = [];
  const pending = new Set();
  function pump() {
    while (pending.size < 2) {
      const next = queue.findIndex(([i]) => !pending.has(i));
      if (next < 0) return;
      const [[i, item]] = queue.splice(next, 1);
      if (active.get(i) !== item || installed.get(i) === item.sha256) continue;
      pending.add(i);
      load(i, item)
        .catch(() => {})
        .finally(() => {
          pending.delete(i);
          pump();
        });
    }
  }
  async function refresh() {
    if (refreshing) return;
    refreshing = true;
    const version = generation;
    try {
      const response = await fetch(
        "/api/creator-map/scene" + (sites.length ? "" : "?layout=1&forest=1"),
        {
          credentials: "omit",
          redirect: "error",
          cache: "no-store",
          signal: AbortSignal.timeout(13000),
        }
      );
      if (!response.ok) throw Error();
      const data = await response.json();
      if (data.geometryId !== "verdant-confluence-compact-v2") throw Error();
      if (!sites.length) {
        if (
          !Array.isArray(data.sites) ||
          !data.sites.length ||
          data.sites.length > 64 ||
          !data.sites.every(
            (site, i) =>
              site.points.length &&
              wasm.omoba_map_key(i) === fingerprint(site.id)
          )
        )
          throw Error();
        sites = data.sites;
        if (preview && !embedded) readDraft();
        if (tour) {
          const category = el("category");
          const labels = {
            tree: text("Trees", "Деревья"),
            vegetation: text("Plants", "Растения"),
            butterfly: text("Butterflies", "Бабочки"),
            rock: text("Rocks", "Камни"),
            decoration: text("Decoration", "Декор"),
            tower: text("Towers", "Башни"),
            nexus: text("Nexuses", "Нексусы"),
          };
          category.add(new Option(text("All categories", "Все категории"), ""));
          for (const [key, name] of Object.entries(labels)) {
            if (sites.some((s) => s.kind === key))
              category.add(new Option(name, key));
          }
          category.onchange = filterSites;
          if (embedded) connectEditor();
          filterSites();
          root.querySelector("aside").hidden = false;
          const index = Math.max(
            0,
            sites.findIndex((s) => s.id === params.get("target"))
          );
          choose(
            index,
            Math.max(
              0,
              sites[index].points.findIndex(
                (p) => p[2] === params.get("instance")
              )
            )
          );
        }
      }
      if (
        data.unavailable ||
        !Number.isSafeInteger(data.revision) ||
        data.revision < revision ||
        !Array.isArray(data.bindings)
      )
        throw Error();
      const next = new Map();
      for (const item of data.bindings) {
        const index = sites.findIndex((s) => s.id === item.requirementId);
        if (
          index < 0 ||
          next.has(index) ||
          !/^[a-f0-9]{64}$/.test(item.sha256) ||
          !Number.isSafeInteger(item.sizeBytes) ||
          item.sizeBytes < 28 ||
          item.sizeBytes > 8388608
        )
          throw Error();
        next.set(index, item);
      }
      if (preview && requested.size) {
        const unavailable = await resolveChoices(next);
        if (version !== generation) return;
        missing = unavailable;
      }
      revision = data.revision;
      lastSuccess = performance.now();
      stale = false;
      // A withdrawal can change effective bindings even at the same revision.
      for (const [i, sha] of installed)
        if (next.get(i)?.sha256 !== sha) unload(i);
      active.clear();
      for (const [i, item] of next) active.set(i, item);
      display();
      // A slow model must never hold up the next revocation check.
      queue = [...next].filter(([i]) => !installed.has(i));
      pump();
    } catch {
      if (preview && requested.size) missing = true;
      if (!lastSuccess) stale = true;
      if (tour && !sites.length)
        set("status", text("Map tour unavailable", "Карта недоступна"));
    } finally {
      refreshing = false;
      if (version !== generation && requested.size) refresh();
      clearExpired();
      display();
    }
  }
  refresh();
  setInterval(refresh, 30000);
  setInterval(() => {
    clearExpired();
    display();
  }, 1000);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) {
      clearExpired();
      refresh();
    }
  });
});
