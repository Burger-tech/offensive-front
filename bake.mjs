// Reuse the browser's seeded terrain and starting positions for the native server.
import { writeFileSync } from "node:fs";
globalThis.location = { search: "" };
globalThis.document = {
  createElement: () => ({ getContext: () => ({ fillRect() {} }) }),
};
const { land, W } = await import("./art.js");
const { owners, realms } = await import("./game.js");
writeFileSync(
  "src/map.bin",
  land.map((v, i) => (v ? owners[i] : 255)),
);
writeFileSync(
  "src/capitals.in",
  JSON.stringify(realms.map((r) => r.x + W * r.y)),
);
