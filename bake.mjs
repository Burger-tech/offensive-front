// Generate the base map and starting positions used by both Rust builds.
import { writeFileSync } from "node:fs";

const W = 960,
  H = 600,
  N = W * H;
let seed = 219;
const rand = () =>
  (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296;
const random = Float32Array.from({ length: 262144 }, rand);
function noise(x, y, k) {
  x /= k;
  y /= k;
  let i = Math.floor(x) + Math.floor(y) * 640,
    u = x % 1,
    v = y % 1;
  return (
    (random[i] * (1 - u) + random[i + 1] * u) * (1 - v) +
    (random[i + 640] * (1 - u) + random[i + 641] * u) * v -
    0.5
  );
}
const land = new Uint8Array(N);
const blobs = [
  [143, 105, 64, 48],
  [182, 72, 52, 35],
  [231, 122, 51, 72],
  [170, 164, 83, 40],
  [124, 193, 41, 37],
  [203, 207, 45, 41],
  [263, 183, 66, 49],
  [304, 213, 45, 47],
  [351, 169, 66, 35],
  [374, 134, 37, 44],
  [305, 99, 52, 48],
  [336, 83, 37, 28],
  [274, 118, 46, 29],
  [74, 140, 19, 23],
  [60, 198, 12, 10],
  [91, 238, 24, 13],
  [161, 259, 16, 10],
  [246, 261, 11, 8],
  [375, 227, 26, 16],
  [431, 177, 13, 21],
  [420, 61, 19, 14],
  [247, 43, 15, 10],
  [72, 62, 17, 14],
  [40, 96, 9, 12],
  [457, 103, 7, 12],
].map((blob) => blob.map((v) => v * 2));
let peaks = 0;
for (let i = 0; i < N; i++) {
  let x = i % W,
    y = (i / W) | 0,
    a = x + noise(x, y, 22) * 21 + noise(x, y, 7) * 8,
    b = y + noise(x + 79, y, 17) * 22 + noise(x, y, 4) * 6;
  let z = -100;
  for (let [cx, cy, w, h] of blobs)
    z = Math.max(
      z,
      (1 - Math.hypot((a - cx) / w, (b - cy) / h)) * Math.min(w, h),
    );
  z += noise(x, y, 2) * 2;
  const m = noise(x, y, 19) + noise(x, y, 8) * 0.46;
  // Keep the original decoration draws so starting borders use the same seed stream.
  rand();
  if (z >= 0) {
    land[i] = 1;
    if (z > 5 && m < -0.15) rand();
    if (z > 8 && m > 0.36 && rand() < 0.039) peaks++;
  }
  if (z < -2 && rand() < 0.016) rand();
}
for (let i = 0; i < peaks; i++) rand();

const realms = [
  [219, 147],
  [312, 91],
  [171, 83],
  [135, 182],
  [293, 204],
  [372, 153],
  [123, 104],
  [218, 86],
  [262, 122],
  [193, 210],
  [306, 145],
  [245, 190],
  [333, 181],
  [171, 133],
].map(([x, y], j) => ({ x: x * 2, y: y * 2, id: j + 1 }));
const owners = new Uint8Array(N);
for (let i = 0; i < N; i++)
  if (land[i]) {
    let x = i % W,
      y = (i / W) | 0;
    for (let r of realms) {
      let a = x - r.x,
        b = y - r.y,
        t = Math.atan2(a, b);
      if (Math.abs(a) > 36 || Math.abs(b) > 36) continue;
      if (
        Math.hypot(a, b * 1.13) <
        26 +
          Math.sin(t * 3 + r.id) * 3 +
          Math.cos(t * 5) * 2 +
          Math.sin(x * 0.4 + y * 0.2) * 1.7 +
          rand() * 2
      )
        owners[i] = r.id;
    }
  }

writeFileSync(
  "src/map.bin",
  land.map((v, i) => (v ? owners[i] : 255)),
);
writeFileSync(
  "src/capitals.in",
  JSON.stringify(realms.map((r) => r.x + W * r.y)),
);
