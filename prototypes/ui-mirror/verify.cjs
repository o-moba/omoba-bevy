// Optional browser regression pass for a checkout or a self-contained export.
// Use an existing Playwright installation. The viewer itself has no dependencies.
const { resolve } = require("node:path");
const { pathToFileURL } = require("node:url");
const assert = require("node:assert/strict");
const { chromium } = require("playwright");
const file = process.argv[2] || resolve(__dirname, "index.html");
(async () => {
  const b = await chromium.launch({
    headless: true,
    executablePath: process.env.CHROMIUM_PATH || undefined,
  });
  try {
    const page = await b.newPage({ viewport: { width: 1280, height: 860 }, hasTouch: true });
    page.setDefaultTimeout(4500);
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("requestfailed", (r) => errors.push(r.failure().errorText + " " + r.url().slice(0, 120)));
    page.on("request", (r) => {
      if (/^https?:/.test(r.url())) errors.push("Network access");
    });
    const click = async (a) =>
      page
        .locator('button[data-do="' + a + '"]')
        .first()
        .click();
    const visit = async (id) =>
      assert.equal(await page.locator("#game").getAttribute("data-screen"), id);
    await page.goto(pathToFileURL(resolve(file)).href + "#favorite");
    await page.evaluate(() => document.fonts.ready);
    const result = await page.evaluate(async () => {
      let problems = [],
        seen = 0,
        tested = 0;
      const ok = (f, why) => {
        if (!f) problems.push(why);
      };
      const rect = (s) =>
          (typeof s === "string" ? document.querySelector(s) : s).getBoundingClientRect(),
        k = rect("#game").height / 360;
      const inside = (c, p) => {
        const a = rect(c),
          b = rect(p);
        return (
          a.left >= b.left - 0.2 &&
          a.right <= b.right + 0.2 &&
          a.top >= b.top - 0.2 &&
          a.bottom <= b.bottom + 0.2
        );
      };
      function size(e) {
        const r = rect(e);
        return [r.width / k, r.height / k].map((v) => Number(v.toFixed(2)));
      }
      for (let [key, url] of Object.entries(assets)) {
        let img = new Image();
        img.src = url;
        try {
          await img.decode();
        } catch (e) {
          problems.push("Asset " + key);
        }
      }
      function cards() {
        for (const row of document.querySelectorAll(".hero-row")) {
          ok(Math.abs(rect(row).right - rect(row.lastElementChild).right) < 0.5, "empty space");
          ok(Math.abs(rect(row).left - rect(row.firstElementChild).left) < 0.5, "left drift");
        }
        for (const el of document.querySelectorAll(".tile"))
          ok(
            size(el).every((t) => t >= 43.9),
            "small target " + el.innerText,
          );
        for (const el of document.querySelectorAll(".tile .label"))
          ok(
            el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight,
            el.innerText + " clipped",
          );
      }
      const tiles = () =>
        Array.from(document.querySelectorAll(".tile")).filter((e) => inside(e, ".roster")).length;
      const counts = () =>
        [...document.querySelectorAll(".hero-row")].map((e) => e.childElementCount).join("/");
      const apart = (a,b) => {
        const x = rect(a), y = rect(b);
        return x.bottom <= y.top || x.top >= y.bottom || x.right <= y.left || x.left >= y.right;
      };
      // Use physical painted bounds after the frame transform, including invisible tap padding.
      function checkTargets(scope) {
        const buttons = [...game.querySelectorAll(scope + " button")];
        for (const [i,el] of buttons.entries()) {
          const key = state.page + " " + el.dataset.do;
          ok(inside(el,game) && size(el).every(v => v >= 43.9), "target size " + key);
          for(const other of buttons.slice(i + 1))
            ok(apart(el,other), key + " touches " + other.dataset.do);
        }
      }
      ok($(".illustration")?.dataset.hero === "mage", "featured Mage pose");
      act("stageArt");
      ok($(".maquette")?.dataset.hero === "mage" && state.pick === "mage", "Mage model switch");
      act("stageArt");
      ok(!showModels && $(".illustration"), "restore illustration");
      const first = size(".tile");
      const visible = tiles();
      ok(visible === 8, "visible " + visible);
      ok(counts() === "4/4/3/3/3", "named");
      cards();
      const star = size(".side-action");
      ok(
        star.every((n) => n >= 44),
        "star hit",
      );
      for (const n of [1, 2]) {
        act("more");
        $(".roster").onscroll();
        ok($(".roster").scrollTop > 0, "scrolling");
      }
      ok(inside('[data-do="hero/adventurer"]', ".roster"), "last hero clipped");
      act("hero/adventurer");
      ok(inside(".tile.selected", ".roster"), "manual scroll lost");
      act("reset");
      act("layout");
      cards();
      ok(tiles() === 17 && counts() === "6/6/5", "overview");
      for (const id of Object.keys(heroes)) {
        act("hero/" + id);
        let h = heroes[id];
        seen++;
        ok($(".hero-line h2").textContent === h.name, id + " heading");
        ok(inside(".hero-line .role", ".hero-line"), id + " role");
        ok(rect(".hero-line").top > rect(".preview-figure").bottom - 1, id + " name vs feet");
        ok(inside(".preview-figure", "#game"), id + " model");
        ok(inside(".playstyle", ".hero-pane"), id + " caption");
        ok($(".playstyle").scrollHeight <= 33, id + " caption tall");
        ok(rect(".side-action").left > rect(".preview-figure").right, id + " action overlaps");
        for (let i = 0; i < 4; i++) {
          act("skill/" + i);
          tested++;
          ok($(".skill-tip").innerText.includes(h.skills[i][0]), id + " title");
          ok($(".skill-tip").innerText.includes(h.skills[i][1]), id + " text");
          ok(
            inside(".skill-tip", "#game") &&
              rect(".skill-tip").right <= rect(".skills").left &&
              rect(".skill-tip").bottom < rect(".side-action").top,
            "tooltip collision",
          );
          ok($(".skill-tip").scrollHeight <= $(".skill-tip").clientHeight + 1, id + " clipped tip");
        }
      }
      for (const role of Object.keys(roles).slice(1)) {
        act("role/" + role);
        cards();
        const names = [...document.querySelectorAll(".tile")].map((e) => e.dataset.do.split("/")[1]);
        ok(
          names.every((i) => heroes[i].role === role) &&
            names.length === Object.values(heroes).filter((h) => h.role === role).length,
          "filter " + role,
        );
        ok(!$(".skill-tip"), "open tip on " + role);
      }
      for (const route of ["hud","hud-lane-fight","target-hero","target-minion","target-structure",
                            "target-neutral","offline-practice","in-match-first","shard-hud"]) {
        act("open/" + route);
        checkTargets(".field-view");
        const nameplates = [...game.querySelectorAll(".nameplate")];
        for (const label of [...nameplates, ...game.querySelectorAll(".objective,.locked-target")]) {
          for (const el of game.querySelectorAll("button, .allies, .minimap, .nameplate")) {
            if (label !== el) ok(apart(label,el), route + " overlap " + label.className + " / " + el.className);
          }
        }
        ok($(".allies").childElementCount === state.scoreSize - 1, "allied roster " + route);
        ok(game.querySelectorAll(".cast").length === 4, "four abilities " + route);
        ok($(".character .field-hero").alt === heroes[state.practice].name, "match hero " + route);
      }
      act("open/hud");
      ok($(".cast.c0 b").textContent === "22" && $(".cast.c1 b").textContent === "0", "Mage mana costs");
      for (const move of ["dash","haste"]) {
        act("movement/" + move);
        ok($(".move-feedback")?.classList.contains(move), move + " response");
      }
      act("ability/1");
      ok($(".skill-card").innerText.includes("Mana Surge"), "ability inspection");
      act("go/hud");
      act("open/scoreboard");
      const board = size(".board");
      for (const t of document.querySelectorAll(".team")) {
        ok(t.querySelectorAll(".score-row").length === 5, "five rows per team");
        for (const row of t.querySelectorAll(".score-row")) {
          ok(inside(row, ".board") && size(row)[1] >= 43.99, "row clipped");
          ok(
            row.scrollWidth <= row.clientWidth + 1 && row.scrollHeight <= row.clientHeight + 1,
            "overflow row",
          );
        }
      }
      ok((rect("#game").bottom - rect(".board").bottom) / k >= 20, "safe bottom");
      ok((rect(".board").top - rect("#game").top) / k >= 12, "safe top");
      ok(document.querySelectorAll(".local").length === 1, "one own row");
      act("open/home");
      ok($(".illustration")?.dataset.hero === "warrior", "featured Warrior pose");
      act("stageArt");
      ok($(".main-hero.maquette") && state.favorite === "warrior", "model keeps favorite");
      act("stageArt");
      const homeControls = [...document.querySelectorAll(".home button")];
      ok(homeControls.length >= 10, "Home destination missing");
      for (const [i, el] of homeControls.entries()) {
        const name = el.getAttribute("aria-label") || el.textContent;
        ok(inside(el, "#game"), name + " outside Home");
        ok(size(el).every(x => x >= 43.9), name + " tap size");
        ok(el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1, name + " clipped");
        const r = rect(el);
        for (const other of homeControls.slice(0, i)) {
          const o = rect(other);
          ok(r.left >= o.right || o.left >= r.right || r.top >= o.bottom || o.top >= r.bottom,
            name + " overlaps " + other.getAttribute("aria-label"));
        }
      }
      ok(inside(".home-signature", "#game"), "Home signature missing");
      ok(rect(".home-signature").right < rect(".utility").left, "Home signature over utility buttons");
      for (const id of Object.keys(heroes)) {
        state.favorite = id;
        act("open/home");
        checkTargets(".home");
        ok($(".hero-link").innerText.toLowerCase() === heroes[id].name.toLowerCase(), id + " Home caption");
        act("open/invitation");
        checkTargets(".home");
      }
      state.favorite = "warrior";
      act("open/home");
      act("modal/modes");
      ok(!$(".home-signature"), "Home label visible through mode chooser");
      act("hide");
      ok($(".home-signature"), "Home signature missing after closing modes");
      act("go/career-history");
      ok(!$(".home-signature"), "Home label visible through History");
      for (const route of ["invitation", "lobby-news", "update-available", "update-required", "protection-prompt", "connection-states"]) {
        act("open/" + route);
        ok(!$(".veil"), route + " must keep Home interactive");
        const banner = rect(".home-notice");
        ok(banner.top >= rect(".identity").bottom && banner.bottom <= rect(".side nav").top, route + " banner overlaps");
        const buttons = [...document.querySelectorAll(".home button")];
        ok(document.querySelectorAll(".side nav button").length === 4, route + " missing link");
        for (const [i, el] of buttons.entries()) {
          const r = rect(el);
          ok(inside(el, "#game") && size(el).every(v => v >= 43.9), route + " small or clipped " + el.ariaLabel);
          ok(el.scrollHeight <= el.clientHeight + 1 && el.scrollWidth <= el.clientWidth + 1, route + " clipped " + el.ariaLabel);
          for (const other of buttons.slice(0, i)) {
            const o = rect(other);
            ok(r.left >= o.right || o.left >= r.right || r.top >= o.bottom || o.top >= r.bottom,
              route + " overlaps " + other.ariaLabel);
          }
        }
      }
      act("open/resume-match");
      ok(!$(".mode") && !!$('.play [data-do="go/reconnect"]'), "Resume must replace the mode and Play");
      act("open/update-required");
      act("modal/modes");
      ok(document.querySelectorAll(".mode-list .option:disabled").length === 3, "Online modes available during mandatory update");
      act("mode/practice");
      ok(state.page === "offline-hero-picker", "Local play blocked by update");
      act("open/collection");
      cards();
      ok(tiles() === 8, "all eight portraits must fit");
      for (let i = 0; i < looks.length; i++) {
        act("look/" + i);
        ok(inside(".art-look", "#game") && inside(".hero-line", "#game"), "look " + i);
      }
      act("reset");
      ok(document.documentElement.scrollWidth <= innerWidth, "horizontal scroll");
      return { seen, tested, first, visible, star, board, problems };
    });
    console.log("Geometry and roster", result);
    assert.deepEqual(result.problems, []);
    await click("locate/PracticeRoster");
    assert.equal(await page.locator(".roster.found-control").count(), 1);
    await click("skill/0");
    await click("role/support");
    assert.equal(await page.locator(".skill-tip").count(), 0);
    await click("show");
    await click("layout");
    await click("hero/chainkeeper");
    await click("confirm");
    assert.equal((await page.locator(".hero-link").innerText()).toLowerCase(), "chainkeeper");
    await click("collection");
    await click("go/face");
    await click("face/Profile picture");
    assert.equal(await page.locator(".wardrobe h3").innerText(), "Profile picture");
    await click("go/weapons");
    await click("weapon/Swift Grip");
    assert.equal(await page.locator(".wardrobe h3").innerText(), "Swift Grip");
    await click("go/collection");
    await click("look/2");
    await click("profile");
    assert.equal((await page.locator(".hero-link").innerText()).toLowerCase(), "chainkeeper");
    await click("launch");
    await click("confirm");
    await visit("offline-practice");
    assert.equal(await page.locator(".character .field-hero").getAttribute("alt"), "Chainkeeper");
    await click("go/scoreboard");
    assert.equal(await page.locator(".score-row").count(), 10);
    await click("modal/gold");
    assert.ok(await page.evaluate(() => {
      const rect = (el) => el.getBoundingClientRect();
      const hint = rect(document.querySelector(".score-note"));
      const board = rect(document.querySelector(".board"));
      const game = rect(document.querySelector("#game"));
      return board.top >= game.top && board.bottom <= game.bottom &&
        [...document.querySelectorAll(".score-row")].every((r) =>
          rect(r).top >= hint.bottom && rect(r).bottom <= board.bottom);
    }), "Gold info must leave all ten players visible");
    await click("modal/gold");
    assert.equal(await page.locator(".score-note").count(), 0);
    await click("closeScore");
    await visit("offline-practice");
    await click("go/shop");
    await click("buy/0");
    await visit("shop-purchase");
    assert.equal(await page.locator(".owned").count(), 1);
    await click("go/offline-practice");
    await click("go/offline-game-menu");
    await click("go/settings-sound");
    await click("go/settings-hud");
    await click("go/home-help");
    await click("back");
    await visit("settings-hud");
    await click("back");
    await visit("offline-game-menu");
    await click("go/offline-return-home");
    await click("modal/modes");
    await click("mode/shard");
    await click("launch");
    await visit("shard-picker");
    assert.equal(await page.locator(".roster .tile").count(), 17);
    assert.equal(await page.locator(".tile.selected .label").innerText(), "Chainkeeper");
    await click("confirm");
    await visit("shard-hud");
    await click("go/shard-score");
    assert.equal(await page.locator(".score-row").count(), 6);
    await click("closeScore");
    await visit("shard-hud");
    await click("open/hud");
    await click("movement/dash");
    assert.ok(await page.locator(".move-feedback.dash").count());
    await click("movement/haste");
    assert.ok(await page.locator(".move-feedback.haste").count());
    await click("go/target-minion");
    await visit("target-minion");
    await click("go/target-structure");
    await visit("target-structure");
    await click("go/target-hero");
    await visit("target-hero");
    await click("go/hud-lane-fight");
    await visit("hud-lane-fight");
    await click("go/hud-help");
    await visit("hud-help");
    await click("open/home");
    await click("go/party-lobby");
    await click("go/party-stage-five");
    await click("go/party-stage-draft");
    await click("inspect/mage");
    await click("go/draft-locked");
    for (const phase of ["party-stage-countdown", "party-stage-loading"]) {
      await click("go/" + phase);
      const visible = await page.evaluate(() => {
        const bottom = document.querySelector(".loading-summary").getBoundingClientRect().top;
        return [...document.querySelectorAll(".load-side")].map(side =>
          [...side.querySelectorAll(".load-player")].filter(player => {
            const r = player.getBoundingClientRect();
            return r.height > 0 && r.bottom <= bottom && player.scrollHeight <= player.clientHeight + 1;
          }).length
        );
      });
      assert.deepEqual(visible, [5, 5], phase);
    }
    await click("go/in-match-first");
    await click("go/chat");
    await page.fill("#chat", "<image>");
    await click("send");
    assert.equal(await page.locator(".comms p").last().textContent(), "You　<image>");
    await page.locator('.comms [data-do="go/reaction-wheel"]').click();
    await click("react/2");
    await click("go/hud");
    await click("go/match-menu");
    await click("go/result");
    await visit("result");
    await click("go/home");
    await click("modal/modes");
    await click("mode/ranked");
    await click("launch");
    await click("go/searching-real");
    await click("go/ranked-draft");
    assert.ok(await page.locator('[data-do="inspect/warrior"]').isDisabled());
    await click("browse");
    await page.fill("#query", "edge_hud.rs");
    await page.locator('#inventory [data-do="open/scoreboard"]').click();
    await visit("scoreboard");
    await page.locator("#capture").setInputFiles({
      name: "local.png",
      mimeType: "image/png",
      buffer: await page.locator("#device").screenshot(),
    });
    await page.locator("#blend").waitFor({ state: "visible" });
    await click("compare/bevy");
    assert.ok(await page.locator("#baseline").isVisible());
    await click("clear");
    assert.ok(await page.locator("#baseline").isHidden());
    await page.goto(pathToFileURL(resolve(file)).href + "#loading-shell");
    await page.locator('[data-do="tip/next"]').waitFor({ state: "visible" });
    await visit("loading-shell");
    const tip = page.locator(".loading-tip span");
    const firstTip = await tip.textContent();
    await click("tip/next");
    assert.notEqual(await tip.textContent(), firstTip);
    await click("tip/prev");
    assert.equal(await tip.textContent(), firstTip);
    await click("reset");
    await click("expand");
    await page.locator('button[data-do="hero/ranger"]').tap();
    await page.locator(".save-star").tap();
    assert.equal((await page.locator(".hero-link").innerText()).toLowerCase(), "ranger");
    await page.keyboard.press("Escape");
    await click("reset");
    // Step links must reconstruct the path, including choices that change the Back destination.
    await click("flowMap");
    const paths = await page.evaluate(() =>
      Object.entries(flows).map(([id, flow]) => [id, flow.steps.length]),
    );
    assert.equal(await page.locator("#inventory .journey").count(), paths.length);
    await page.fill("#query", "PracticeRoster");
    await page.locator('#inventory [data-do="replay/practice-score@4"]').click();
    await visit("scoreboard");
    assert.ok(page.url().endsWith("#flow/practice-score/4"));
    await page.reload();
    assert.equal(await page.locator(".local .player small").textContent(), "Mage");
    await click("closeScore");
    await visit("offline-practice");
    await page.goBack();
    await visit("scoreboard");
    await page.locator('#caption [aria-label="Previous flow step"]').click();
    await visit("offline-practice");
    await page.locator('#caption [aria-label="Next flow step"]').click();
    await visit("scoreboard");
    await click("leaveFlow");
    assert.ok(page.url().endsWith("#scoreboard"));
    for (const [id, length] of paths) {
      await page.evaluate(
        ([id, length]) => {
          if (!replayFlow(id, length) || !$("#caption .stepper"))
            throw new Error(id + " is not playable");
        },
        [id, length],
      );
    }
    await click("reset");
    const routes = await page.evaluate(() => Object.keys(screens));
    const nativeIds = await page.evaluate(() => Object.keys(evidence));
    if (nativeIds.length) {
      await click("browse");
      await click("scope/Bevy");
      const attached = await page.locator('#inventory [data-do^="open/"]').evaluateAll(
        (buttons) => buttons.map((button) => button.dataset.do.slice(5)),
      );
      assert.deepEqual(attached.sort(), nativeIds.sort());
      await page.keyboard.press("Escape");
    }
    // Visit each route through the actual navigation, including native gaps.
    for (const id of routes) {
      const issues = await page.evaluate(async (id) => {
        const issues = [];
        act("open/" + id);
        const frame = game.getBoundingClientRect();
        if (
          !game.children.length ||
          game.innerHTML.includes("undefined") ||
          !game.querySelector("button[data-do]")
        )
          issues.push("empty or incomplete");
        if (location.hash !== "#" + id || game.dataset.screen !== id) issues.push("route");
        if (!$("#source-info").textContent.includes(screens[id].source)) issues.push("source");
        if (game.dataset.view !== screens[id].view) issues.push("wrong screen family");
        const palette = getComputedStyle(game);
        const ink = palette.getPropertyValue("--tc-text-on-gold").trim();
        if (!ink || !palette.getPropertyValue("--tc-window").includes("linear-gradient"))
          issues.push("missing Terrace palette or panel");
        const testInk = document.createElement("span");
        testInk.style.color = ink;
        game.appendChild(testInk);
        const expected = getComputedStyle(testInk).color;
        testInk.remove();
        for (const button of game.querySelectorAll(".choice.strong:enabled")) {
          if (getComputedStyle(button).color !== expected) issues.push("primary action contrast");
        }
        if (id === "shop" || id === "shop-purchase") {
          const offers = game.querySelectorAll(".product");
          if (offers.length !== catalog.items.length || !game.querySelector(".product em"))
            issues.push("shop catalogue or shortfall missing");
          for (const offer of offers) {
            const label = offer.querySelector("strong").getBoundingClientRect();
            const card = offer.getBoundingClientRect();
            if (label.bottom > card.bottom || label.right > card.right) issues.push("shop price clipped");
          }
        }
        if (id === "result" || id === "defeat") {
          if (game.querySelectorAll(".score-row").length !== 10) issues.push("incomplete teams");
        }
        if (id === "collection") {
          const tabs = [...game.querySelectorAll(".filters button")].map((b) => b.textContent);
          if (tabs.join("/") !== "All/Weapons/Face/Included/Studio") issues.push("appearance order");
        }
        if (!game.querySelector("[data-bevy]")) issues.push("no native anchors");
        for (const name of Object.keys(screens[id].controls || {})) {
          if (!game.querySelector('[data-bevy="' + name + '"]')) issues.push("Control " + name);
        }
        for (const el of game.querySelectorAll("button, input, .score-row, h1, h2, .sheet, .surface")) {
          if (el.closest(".scroll,.roster")) continue;
          const bounds = el.getBoundingClientRect();
          if (
            bounds.top < frame.top - 0.8 ||
            bounds.bottom > frame.bottom + 0.8 ||
            bounds.left < frame.left - 0.8 ||
            bounds.right > frame.right + 0.8
          )
            issues.push(el.className + " outside frame");
          if (el.clientWidth && el.scrollWidth > el.clientWidth + 2)
            issues.push(el.className + " overflows");
        }
        for (const button of game.querySelectorAll('[data-do^="go/"]')) {
          if (!Object.hasOwn(screens, button.dataset.do.slice(3))) issues.push(button.dataset.do);
        }
        for (const image of game.querySelectorAll("img")) await image.decode();
        if (previousDesign[id]) {
          act("compare/before");
          await $("#baseline").decode();
          if ($("#baseline").hidden || !game.inert || $("#baseline").style.opacity !== "1")
            issues.push("Previous design did not take focus");
          act("compare/design");
          if (game.inert || !$("#baseline").hidden) issues.push("Cannot resume after comparison");
        }
        if (reference()) {
          act("compare/overlay");
          await $("#baseline").decode();
          act("compare/design");
        }
        return issues;
      }, id);
      assert.deepEqual(issues, [], id + " " + issues);
    }
    await page.reload();
    await visit(routes.at(-1));
    await page.close();
    assert.deepEqual(errors, []);
    console.log(
      paths.length +
        " flows, " +
        routes.length +
        " screens, source links, local comparison, tap, shop, chat, party, draft and both team sizes passed.",
    );
  } finally {
    await b.close();
  }
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
