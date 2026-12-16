import { chromium } from "playwright";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
const host = "127.0.0.1:5197";
const server = spawn(
  process.argv[2] || "target/release/offensive-front",
  [host],
  { stdio: ["ignore", "pipe", "inherit"] },
);
let b;
try {
  await new Promise((resolve, reject) => {
    server.stdout.once("data", resolve);
    server.once("error", reject);
    server.once("exit", () => reject(Error("Server exited")));
  });
  b = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
    args: ["--no-sandbox"],
  });
  const errors = [];
  async function join(name) {
    const p = await b.newPage({ viewport: { width: 1360, height: 820 } });
    p.setDefaultTimeout(7000);
    p.on("pageerror", (e) => {
      console.error(e);
      errors.push(e);
    });
    await p.goto("http://" + host + "/?lan=1");
    await p.fill("#nickname", name);
    await p.click("#join button");
    await p.waitForSelector("#roster");
    return p;
  }
  const a = await join("Ava"),
    c = await join("Kai");
  await a.click("#launch");
  await a.waitForSelector("dialog", { state: "hidden" });
  await c.waitForSelector("dialog", { state: "hidden" });
  assert.ok(await c.isDisabled("#pause"));
  await a.mouse.click(766, 415);
  await c.mouse.click(610, 300);
  await a.waitForFunction(() =>
    document.querySelector("#hint").innerText.includes("Expanding"),
  );
  await c.waitForFunction(() =>
    document.querySelector("#hint").innerText.includes("Expanding"),
  );
  await c.click("#build");
  await c.click("#sheet button:not(#dismiss)");
  await c.waitForFunction(() =>
    document.querySelector("#feedback").textContent.includes("complete"),
  );
  await a.click("#pause");
  await a.waitForFunction(
    () => document.querySelector("#pause").dataset.paused === "true",
  );
  await c.waitForFunction(
    () => document.querySelector("#pause").dataset.paused === "true",
  );
  const gold = await c.innerText("#stats");
  const territory = await c.innerText("#goal");
  await c.reload();
  await c.waitForFunction(() =>
    document.querySelector("#lan").textContent.includes("2"),
  );
  assert.equal(await c.innerText("#stats"), gold);
  assert.equal(await c.innerText("#goal"), territory);
  await a.close();
  await c.waitForFunction(() => !document.querySelector("#pause").disabled);
  await c.click("#pause");
  await c.waitForFunction(
    () => document.querySelector("#pause").dataset.paused === "false",
  );
  await c.click("#lan");
  c.once("dialog", (d) => d.accept());
  await c.click("#reset");
  await c.waitForSelector("#launch");
  assert.deepEqual(errors, []);
  console.log("Multiplayer checks passed");
} finally {
  await b?.close();
  server.kill();
}
