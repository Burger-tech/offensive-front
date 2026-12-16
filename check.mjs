import { chromium } from "playwright";
import { createServer } from "vite";
import assert from "node:assert/strict";
const server = await createServer({ server: { port: 5181 } });
await server.listen();
let browser;
try {
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
    args: ["--no-sandbox"],
  });
  const page = await browser.newPage({
    viewport: { width: 1360, height: 820 },
  });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(server.resolvedUrls.local[0]);
  await page.waitForSelector("#sent:not(:empty)");
  await page.mouse.click(766, 415);
  const measurements = await page.evaluate(async () => {
    const g = await import("/game.js");
    let changes = 0,
      area = g.player.area,
      initial = g.steps;
    const timer = setInterval(() => {
      if (g.player.area !== area) changes++;
      area = g.player.area;
    }, 16);
    await new Promise((resolve) => setTimeout(resolve, 1100));
    clearInterval(timer);
    return { changes, steps: g.steps - initial };
  });
  console.log(measurements);
  assert.ok(measurements.changes >= 11);

  await page.waitForFunction(() =>
    document.querySelector("#time").innerText.includes("Day 2"),
  );
  await page.click("#pause");
  assert.match(await page.innerText("#hint"), /Expanding/);
  await page.click("#build");
  await page.click("#sheet button:not(#dismiss)");
  assert.equal(await page.innerText("#feedback"), "Farm built");
  await page.click("#economy");
  await page.click("#sell");
  assert.equal(await page.innerText("#feedback"), "Trade complete");
  await page.evaluate(async () => {
    const game = await import("/game.js");
    const { land, W } = await import("/art.js");
    const p = game.player;
    p.wave = null;
    const island = land.findIndex(
      (v, i) => v && game.overseas(p, i) && !game.owners[i],
    );
    const before = p.gold;
    if (!game.start(p, island, 0.2) || p.gold !== before - 350)
      throw Error("Expedition failed");
    for (let i = 0; i < 2500 && !game.end; i++) {
      game.tick();
      if (i % 500 === 0)
        for (const r of game.realms) {
          if (r.area !== game.owners.filter((id) => id === r.id).length)
            throw Error("Incorrect land count");
          if (r.area && game.owners[r.y * W + r.x] !== r.id)
            throw Error("Missing capital");
          if (!(r.army >= 0 && r.army <= r.pop && r.food >= 0 && r.gold >= 0))
            throw Error("Invalid economy");
        }
    }
  });
  await page.click("#gear");
  await page.click("#new");
  await page.selectOption("#count", "6");
  await page.selectOption("#difficulty", "Veteran");
  await page.selectOption("#target", "30");
  await page.click("#launch");
  await page.waitForURL("**/?count=6&difficulty=Veteran&goal=30");
  await page.waitForSelector("#sent:not(:empty)");
  assert.equal(await page.locator("#list button").count(), 6);
  assert.match(await page.innerText("#goal"), /30%/);
  await page.click("#layers");
  await page.uncheck("#labels");
  await page.click("#close");
  await page.click("#overview");
  await page.click("#home");
  assert.deepEqual(errors, []);
  console.log("Gameplay checks passed");
} finally {
  await browser?.close();
  await server.close();
}
