// Rasterize individual CSS/SVG layers at phone density. Never bake labels, game state,
// hit areas or full screens. Run with the same Playwright installation as verify.cjs.
const { chromium } = require("playwright");
const { resolve, join } = require("node:path");
const { pathToFileURL } = require("node:url");
const fs = require("node:fs");
const dest = resolve(__dirname, "../../client/assets/ui/terrace");
fs.mkdirSync(dest, { recursive: true });
for (const file of ["terrace", "lead-warrior", "lead-mage"]) {
  fs.copyFileSync(
    join(__dirname, "art", file + ".webp"),
    join(dest, file + ".webp"),
  );
}
(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  try {
    const page = await browser.newPage({
      viewport: { width: 1400, height: 920 },
      deviceScaleFactor: 2,
      reducedMotion: "reduce",
    });
    await page.goto(
      pathToFileURL(join(__dirname, "index.html")).href + "#home",
    );
    await page.waitForSelector(".scene.home");
    await page.addStyleTag({
      content: `
    html,body,#device,#game{background:transparent!important;box-shadow:none!important;border:none!important;overflow:visible!important}
    #game{transform:none!important;position:fixed!important;left:0!important;top:0!important;z-index:99999!important}
    body>*:not(#game){display:none!important}
    #game .scene{isolation:isolate;position:relative;inset:auto;overflow:hidden;background:transparent!important}
    #game .export{position:relative!important;inset:auto!important;margin:0!important;transform:none!important;flex:none!important}
    #game .tile :is(.label,.tag){display:none}
    #game .tile{width:100px!important;height:92px!important}
    #game :is(.frames,.figures):before {display:none}
    #game .frames .tile img {visibility:hidden}
    #game .figures .tile{background:none!important;width:184px!important;clip-path:none!important}
    #game .figures .tile .face{background:none;inset:0;clip-path:none;overflow:hidden;mask-image:linear-gradient(black 49%,#000b 69%,#0002 86%,transparent)}
    #game .figures .face:before,#game .figures .face:after{display:none}
    #game .chips {display:grid;grid-template-columns:repeat(8,48px);color:white}
    #game .chips svg{width:48px;height:48px}
    #game .home:not(.shade):before{display:none}
    #game .utility-casts{gap:0!important;width:288px!important;display:grid!important;grid-template-columns:repeat(6,48px)!important;}
    #game .utility-casts button{height:48px!important;width:48px!important;inset:auto!important;flex:none!important;min-width:0!important;margin:0!important;}
    #game .joystick i{display:none}
    #game .thumb i{display:grid}
    #game .thumb, #game .thumb:before, #game .thumb:after{background:none;box-shadow:none;border:0}
    #game .thumb i{width:56px;height:56px}
    #game .thumb i svg{width:28px;height:28px}
    #game .attack {width:96px;height:96px}
    #game .attack svg{width:52px;height:52px}
  `,
    });
    await page.evaluate(() => {
      document.body.append(game);
    });
    async function layer(name, width, height, render) {
      const html =
        typeof render === "string" ? render : await page.evaluate(render);
      await page.evaluate(
        async ({ html, width, height }) => {
          game.innerHTML = html;
          for (const el of [game, game.firstElementChild]) {
            el.style.width = width + "px";
            el.style.height = height + "px";
          }
          await Promise.all(
            Array.from(game.querySelectorAll("img"), (i) => i.decode()),
          );
        },
        { html, width, height },
      );
      await page.screenshot({
        path: join(dest, name + ".png"),
        omitBackground: true,
        clip: { x: 0, y: 0, width, height },
        animations: "disabled",
      });
    }
    // The client slices only the quiet perimeter of each layer. Every
    // state is text-free and uses the same rules as the interactive controls.
    for (const [name, style] of [
      ["primary", "strong"],
      ["secondary", ""],
      ["danger", "danger"],
    ]) {
      for (const [suffix, interaction] of [
        ["", ""],
        ["-hover", "hot"],
        ["-pressed", "down"],
        ["-disabled", ""],
      ]) {
        await layer(
          "button-" + name + suffix,
          64,
          48,
          `<button class="tc-button ${style} ${interaction}" ${suffix === "-disabled" ? "disabled" : ""}></button>`,
        );
      }
    }
    await layer("window-frame", 96, 96, '<div class="tc-panel"></div>');
    await layer("tile-frame", 64, 64, '<div class="tc-tile"></div>');
    await layer("sky-haze", 792, 360, '<div class="terrace-haze"></div>');
    await layer("stage-halo", 256, 256, '<div class="terrace-halo"></div>');
    if (process.argv.includes("--shell")) return;
    await layer(
      "glyphs",
      384,
      144,
      () =>
        `<div class="chips">${["heroes", "wardrobe", "book", "party", "rank", "arena", "swords", "signal", "gem", "coin", "recall", "star"].map(emblem).join("")}${["star", "next", "up", "account", "info", "menu", "face", "check", "back", "dense", "normal", "score"].map((k) => icon(k, k === "star")).join("")}</div>`,
    );
    // A row can hold three to six cards. Only the decorative frame
    // stretches. The native widget crops each figure at its own aspect.
    await layer("roster-figures", 736, 460, () => {
      state.pick = null;
      return `<div class="scene gallery figures" style="display:grid;grid-template-columns:repeat(4,184px);align-content:start">${Object.keys(
        heroes,
      )
        .map((id) => tile(id))
        .join("")}</div>`;
    });
    await layer("portraits", 600, 552, () => {
      const ids = Object.keys(heroes);
      if (ids.length !== 17 || ids[0] !== "warrior")
        throw Error("Update the native atlas layout");
      return `<div class="scene gallery frames" style="display:grid;grid-template-columns:repeat(6,100px);align-content:start">${[
        false,
        true,
      ]
        .map((on) =>
          ids
            .map((id) => {
              state.pick = on ? id : null;
              return tile(id);
            })
            .join(""),
        )
        .join("")}</div>`;
    });
    await layer(
      "shade",
      792,
      360,
      () => '<div class="scene home shade"></div>',
    );
    await layer(
      "gallery",
      792,
      360,
      () => '<div class="scene hero-view gallery"></div>',
    );
    await layer(
      "play",
      204,
      55,
      () =>
        '<div class="scene home"><div class="play export"><button style="width:204px" class="primary export"></button></div></div>',
    );
    await layer(
      "nav",
      184,
      47,
      () =>
        '<div class="scene home"><div class="side export"><nav class="export"><button></button></nav></div></div>',
    );
    await layer(
      "caption",
      212,
      46,
      () =>
        '<div class="scene home"><div class="hero-caption export" style="width:100%;height:100%"></div></div>',
    );
    await layer(
      "mode",
      204,
      50,
      () =>
        '<div class="scene home"><div class="play export"><button style="width:204px;height:50px" class="mode export"></button></div></div>',
    );
    await layer(
      "shadow",
      186,
      28,
      () =>
        '<div class="scene home"><div class="landing-shadow export"></div></div>',
    );
    await layer(
      "joystick",
      114,
      114,
      () =>
        '<div class="scene field-view"><button class="joystick export"></button></div>',
    );
    await layer(
      "thumb",
      64,
      64,
      () =>
        `<div class="scene field-view"><button class="thumb joystick export" style="width:64px;height:64px"><i>${emblem("star")}</i></button></div>`,
    );
    await layer(
      "attack",
      100,
      100,
      () =>
        `<div class="scene field-view"><button class="attack" style="top:2px;left:2px">${emblem("sword")}</button></div>`,
    );
    await layer(
      "cast-discs",
      288,
      48,
      () => `<div class="scene field-view"><div class="utility-casts export">
    <button class="minion-btn">${emblem("minion")}</button><button class="tower-btn">${emblem("tower")}</button>
    <button class="hit">${icon("target")}</button><button class="haste">${emblem("haste")}</button>
    <button class="dash">${emblem("dash")}</button><button class="hit">${icon("chat")}</button>
    </div></div>`,
    );
  } finally {
    await browser.close();
  }
})();
