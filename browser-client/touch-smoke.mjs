const { webkit, chromium } = await import(
  process.env.OMOBA_PLAYWRIGHT_MODULE ||
    "../../omoba-web/node_modules/playwright/index.mjs"
);
import assert from "node:assert/strict";
const [
  engine = "webkit",
  url = "http://127.0.0.1:3186/index.html",
  name = engine,
] = process.argv.slice(2);
const browser =
  engine === "webkit"
    ? await webkit.launch({
        executablePath: process.env.OMOBA_WEBKIT_EXECUTABLE,
      })
    : await chromium.launch({
        channel: "chrome",
        args: ["--enable-unsafe-swiftshader"],
      });
const page = await browser.newPage({
  locale: "en-US",
  viewport: { width: 852, height: 393 },
  isMobile: true,
  hasTouch: true,
  deviceScaleFactor: 2,
});
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
page.on("response", (response) => {
  if (!response.ok() && response.status() >= 400)
    errors.push(response.status() + " " + response.url());
});
page.on("console", (m) => {
  if (["warning", "error"].includes(m.type()))
    console.log(m.type(), m.text().slice(0, 300));
});
const state = () =>
  page.evaluate(() => {
    let w = window.__omobaPractice;
    return (
      w && {
        frames: w.omoba_practice_frames(),
        x: w.omoba_practice_x(),
        z: w.omoba_practice_z(),
        accepted: w.omoba_practice_accepted_actions(),
        mana: w.omoba_practice_mana(),
        round: w.omoba_practice_round(),
        status: w.omoba_touch_stat(4),
        text: document.querySelector("#score").innerText,
      }
    );
  });
try {
  await page.goto(url, { waitUntil: "domcontentloaded", timeout: 90000 });
  console.log(
    "url",
    page.url(),
    await page.evaluate(() => [
      innerWidth,
      innerHeight,
      !!document.createElement("canvas").getContext("webgl2"),
    ]),
  );
  await page.waitForFunction(
    () =>
      window.__omobaPractice?.omoba_practice_frames?.() > 12 &&
      window.__omobaPractice.omoba_practice_3d() === 1 &&
      document.querySelector("#loading").hidden,
    null,
    { timeout: 150000 },
  );
  await page.waitForTimeout(400);
  let start = await state();
  console.log("start", start);
  await page.screenshot({ path: name + ".png" });
  await page.touchscreen.tap(535, 140);
  await page.waitForFunction(({ x, z }) => {
    const game = window.__omobaPractice;
    return Math.hypot(game.omoba_practice_x() - x, game.omoba_practice_z() - z) > 0.1;
  }, start);
  let moved = await state();
  console.log("moved", moved);
  assert(Math.hypot(start.x - moved.x, start.z - moved.z) > 0.1);
  for (const key of [0, 1, 2, 3])
    await page.locator('[data-key="' + key + '"]').tap();
  await page.waitForFunction(({ accepted, mana }) => {
    const game = window.__omobaPractice;
    return game.omoba_practice_accepted_actions() > accepted && game.omoba_practice_mana() < mana;
  }, moved);
  let skill = await state();
  console.log("skill", skill);
  assert(skill.accepted > moved.accepted && skill.mana < moved.mana);
  await page.locator("#pause").tap();
  await page.waitForFunction(
    () => window.__omobaPractice.omoba_touch_stat(4) === 1,
  );
  await page.locator("#pause").tap();
  await page.waitForFunction(
    () => window.__omobaPractice.omoba_touch_stat(4) === 0,
  );
  await page.locator("#menu").tap();
  await page.locator("#hero").selectOption("6");
  await page.locator("#start").tap();
  await page.waitForFunction(
    () => window.__omobaPractice.omoba_practice_round() > 1 &&
      window.__omobaPractice.omoba_touch_stat(3) === 6 &&
      document.querySelector("#sheet").hidden,
  );
  console.log("new match", await state());
  assert.deepEqual(errors, []);
  console.log("PASS");
} finally {
  await page.screenshot({ path: name + "-end.png" }).catch(() => {});
  await browser.close();
}
