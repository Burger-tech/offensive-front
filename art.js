export function canvas(w, h) {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  return c.getContext("2d");
}
const palette = {
  x: "#352434",
  g: "#f3a32d",
  y: "#ffda54",
  w: "#fff4bb",
  o: "#b75b25",
  b: "#667999",
  s: "#c4daed",
  a: "#ffffff",
  r: "#dd5543",
  h: "#885139",
  l: "#90ce55",
  d: "#337140",
  p: "#508bf5",
};
const sprites = {
  crown: [
    "..x....x....x..",
    ".xyx..xyx..xyx.",
    ".xgx..xgx..xgx.",
    ".xgyxxgygxxygx.",
    ".xgyygywgyyygx.",
    "..xgyyyyyyygx..",
    "..xgggrrrgggx..",
    "..xoyyrrryyox..",
    "..xxxxxxxxxxx..",
    "..xwyyyyyyygx..",
    "..xggggggggox..",
    "...xxxxxxxxx...",
  ],
  coin: [
    ".....xxxxx....",
    "...xxyyyywxx..",
    "..xywgggggyyx.",
    ".xygooyyyogyx.",
    ".xwgooyggogyxx",
    ".xygoyyggogyox",
    ".xygooyggogyox",
    ".xygooyggogyox",
    ".xgoyyyyyoogox",
    "..xggoooooggox",
    "...xgyyyyygox.",
    "....xxoooxxx..",
    "......xxx.....",
  ],
  grain: [
    "..........xyx..",
    ".........xwyx..",
    "......xx.xggx..",
    "......xyxxxxyxx",
    "......xwyxxyygx",
    "...xx..xgxggxx.",
    "...xyyx.xxxx...",
    "...xwygxxyygx..",
    "....xxgxygxx...",
    "..xyx.xxxx.....",
    "..xygxxyygx....",
    "...xxxggxx.....",
    "....xxx........",
    "...xgx.........",
    "..xgx..........",
    "..xx...........",
  ],
  people: [
    "....xxxx.......",
    "...xwyygx.xxx..",
    "...xygggxxyygx.",
    "...xwwyyxxwwyx.",
    "...xyyygxxwygx.",
    "....xggx..xgx..",
    "..xxxxxxx.xxx..",
    ".xssaaassxylldx",
    "xpssssssspxlldx",
    "xppsssssppxdddX",
    "xpppppppppxxxx.",
    ".xxxxxxxxx.....",
  ],
  troops: [
    "......xxx......",
    ".....xygyx.....",
    "...xxxygyxxx...",
    "..xassygysbbx..",
    ".xasssygysbbbx.",
    ".xssbbygybbbbx.",
    ".xyyyyyyyyyyyx.",
    ".xgggggygggggx.",
    ".xsxxxygyxxxbx.",
    ".xsbxxygyxxbbx.",
    ".xsbxxygyxxbbx.",
    ".xsbxxgggxxbbx.",
    "..xbx.xxx.xbx..",
    "...xx.....xx...",
  ],
  conquer: [
    "xx...........xx",
    "xsx.........xax",
    "xbax.......xasx",
    ".xbax.....xasx.",
    "..xbax...xasx..",
    "...xbax.xasx...",
    "....xbaxasx....",
    ".....xassx.....",
    "..x..xasbax..x.",
    ".xyxxasxxbaxxyx",
    "..xyysx..xbyyx.",
    "..xhyx....xyhx.",
    ".xhxxyx..xyxxhx",
    "xyx..x....x..xy",
    "xx...........xx",
  ],
  build: [
    ".....xxxx......",
    "....xassbx.....",
    "...xassbbbx....",
    "..xassbbbbsx...",
    "..xssbbxasssx..",
    "...xbbxhxasssx.",
    "....xxhhxxssbx.",
    "....xghx..xbx..",
    "...xghx....x...",
    "..xghx.........",
    ".xghx..........",
    "xghx...........",
    "xhx............",
    ".x.............",
  ],
  economy: [
    "........xxxx...",
    ".......xywyyx..",
    ".......xggggx..",
    "...xxxxxyyyyx..",
    "..xywyyxggggx..",
    "..xggggxyyyyx..",
    "..xyyyyxggggx..",
    "..xggggxxyyyxx.",
    "..xyyyyxywwwygx",
    "..xgggxygoyogyx",
    "..xyyyxygyygogx",
    "..xgggxygoyogox",
    "...xxxxxygyyox.",
    "........xxxxx..",
  ],
};
export function icon(key) {
  const c = canvas(16, 16),
    s = sprites[key];
  s.forEach((line, y) =>
    [...line].forEach((v, x) => {
      if (v !== ".") {
        c.fillStyle = palette[v] || palette.x;
        c.fillRect(
          x + Math.floor((16 - s[0].length) / 2),
          y + Math.floor((16 - s.length) / 2),
          1,
          1,
        );
      }
    }),
  );
  return '<img alt="" src="' + c.canvas.toDataURL() + '">';
}
export const W = 960,
  H = 600,
  N = W * H;
let seed = 219;
export const rand = () =>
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
export const land = new Uint8Array(N),
  terrain = canvas(W * 2, H * 2);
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
function rect(c, color, x, y, w, h) {
  c.fillStyle = color;
  c.fillRect(x, y, w, h);
}
const tile = (...args) => rect(terrain, ...args);
const peaks = [],
  trees = [];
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
  let color =
    z < -19
      ? "#16527a"
      : z < -11
        ? "#19608a"
        : z < -6
          ? "#1b7498"
          : z < -3
            ? "#218eaa"
            : z < -1
              ? "#37b5bf"
              : z < 0
                ? "#92e1ce"
                : z < 1
                  ? "#e7bd77"
                  : z < 2.6
                    ? "#ffe39b"
                    : z < 3.4
                      ? "#b5c969"
                      : m < -0.25
                        ? "#79b859"
                        : m < -0.08
                          ? "#91c75f"
                          : m < 0.1
                            ? "#a1cf68"
                            : m < 0.28
                              ? "#b0d56e"
                              : "#bcd579";
  tile(color, x * 2, y * 2, 2, 2);
  tile(
    rand() < 0.5
      ? z < 0
        ? "#fff2ae05"
        : "#fff2ae10"
      : z < 0
        ? "#14352b05"
        : "#14352b0d",
    x * 2,
    y * 2,
    2,
    2,
  );
  if (z >= 0) {
    land[i] = 1;
    if (z > 5 && m < -0.15 && rand() < 0.14) trees.push([2 * x, 2 * y]);
    if (z > 8 && m > 0.36 && rand() < 0.039) peaks.push([2 * x, 2 * y]);
  }
  if (z < -2 && rand() < 0.016)
    tile("#b1efff45", 2 * x, 2 * y, (rand() * 5 + 2) | 0, 1);
}
for (let [x, y] of trees) {
  tile("#315b3966", x - 2, y, 6, 2);
  tile("#54472d", x, y - 1, 1, 3);
  for (let j = 0; j < 6; j++) {
    let r = (j / 2) | 0;
    tile("#246849", x - r, y - 6 + j, 2 * r + 1, 1);
    tile(j < 2 ? "#8fc749" : "#43964b", x - r, y - 6 + j, r + 1, 1);
  }
}
for (let [x, y] of peaks) {
  let h = 8 + ((rand() * 11) | 0);
  for (let j = 0; j < h; j++) {
    let r = (j * 0.72) | 0;
    tile("#535e55", x - r - 1, y - h + j, 2 * r + 3, 1);
    tile(j < h * 0.34 ? "#fffcec" : "#b3af8b", x - r, y - h + j, r + 1, 1);
    tile(j < h * 0.29 ? "#d3dde0" : "#777b70", x + 1, y - h + j, r, 1);
  }
}
export function castle(color) {
  const c = canvas(32, 32),
    r = (...a) => rect(c, ...a),
    ink = "#292736";
  r("#15212c66", 2, 28, 29, 3);
  r(ink, 15, 1, 1, 12);
  r(ink, 16, 1, 10, 6);
  r(color, 16, 2, 9, 4);
  r("#ffffff77", 16, 2, 8, 1);
  for (let [x, y, w] of [
    [9, 12, 13],
    [2, 19, 8],
    [21, 19, 8],
  ]) {
    r(ink, x, y, w, 30 - y);
    r("#ece1c9", x + 1, y + 1, w - 2, 28 - y);
    r("#9c94a0", x + w - 3, y + 1, 2, 28 - y);
    for (let j = 0; j <= 5; j++) {
      let a = Math.floor((j * w) / 10);
      r(ink, x + (w >> 1) - a - 1, y - 6 + j, 2 * a + 3, 1);
      if (j) r(color, x + (w >> 1) - a, y - 6 + j, 2 * a + 1, 1);
    }
    r(ink, x + (w >> 1) - 1, y + 2, 2, 4);
  }
  r(ink, 8, 22, 15, 8);
  r("#d1c4b3", 9, 23, 13, 6);
  r(ink, 13, 25, 5, 5);
  r(ink, 14, 24, 3, 2);
  return c.canvas;
}
