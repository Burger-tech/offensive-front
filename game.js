import { W, N, land, rand, castle } from "./art.js";
export const hz = 20,
  dirty = new Set();
const params = new URLSearchParams(location.search);
if (import.meta.env?.MODE !== "pages" && params.has("lan")) {
  params.set("count", "14");
  params.set("goal", "55");
  params.set("difficulty", "Standard");
}
export const difficulty = ["Relaxed", "Standard", "Veteran"].includes(
  params.get("difficulty"),
)
  ? params.get("difficulty")
  : "Standard";
export const goal = [30, 55, 75].includes(+params.get("goal"))
  ? +params.get("goal")
  : 55;
const count = [6, 10, 14].includes(+params.get("count"))
  ? +params.get("count")
  : 14;
export const realms = [
  ["Aurelia", "#3987ff", 219, 147],
  ["Veyra", "#f45858", 312, 91],
  ["Eldwyn", "#20b573", 171, 83],
  ["Solara", "#ffb62e", 135, 182],
  ["Dravik", "#ae69fa", 293, 204],
  ["Kaelor", "#ff8042", 372, 153],
  ["Rimehold", "#47cdda", 123, 104],
  ["Orinth", "#e96caa", 218, 86],
  ["Sable", "#8187ff", 262, 122],
  ["Briar", "#9ad537", 193, 210],
  ["Thorne", "#dd9052", 306, 145],
  ["Caelum", "#12a2bf", 245, 190],
  ["Ember", "#d8462c", 333, 181],
  ["Aster", "#a672b2", 171, 133],
]
  .slice(0, count)
  .map(([name, color, x, y], j) => ({
    name,
    color,
    x: x * 2,
    y: y * 2,
    id: j + 1,
    flag: castle(color),
    area: 0,
    edge: new Set(),
    gold: 1250,
    food: 840,
    pop: 12500,
    army: 3200,
    tax: 20,
    levy: 30,
    remainder: { food: 0, gold: 0, pop: 0, army: 0 },
    build: [1, 1, 1, 0],
  }));
export const owners = new Uint8Array(N),
  dirs = [1, -1, W, -W],
  player = realms[0],
  total = land.reduce((a, b) => a + b);
export const buildings = [
  ["Farm", 300, "Produces 45 food per day"],
  ["Town", 600, "Houses 5,000 more people and adds 15 births per day"],
  ["Market", 450, "Earns 26 gold per day from trade"],
  [
    "Barracks",
    500,
    "Trains 35 more troops per day and improves defense by 12%",
  ],
];
const islands = new Uint16Array(N);
let group = 0;
for (let i = 0; i < N; i++)
  if (land[i] && !islands[i]) {
    const cells = [i];
    islands[i] = ++group;
    for (const cell of cells)
      for (const d of dirs) {
        const j = cell + d;
        if (land[j] && !islands[j]) {
          islands[j] = group;
          cells.push(j);
        }
      }
  }
export function overseas(r, i) {
  return (
    islands[i] !== islands[r.y * W + r.x] &&
    !owners.some((id, j) => id === r.id && islands[j] === islands[i])
  );
}
export function price(r, i) {
  return Math.round(
    buildings[i][1] *
      (1 + 0.35 * Math.max(0, r.build[i] - (i === 3 ? 0 : 1))) ** 1.6,
  );
}
function frontier(i) {
  const id = owners[i];
  if (!id) return;
  const set = realms[id - 1].edge;
  if (dirs.some((d) => land[i + d] && owners[i + d] !== id)) set.add(i);
  else set.delete(i);
}
function claim(i, r) {
  let old = realms[owners[i] - 1];
  if (old) {
    old.area--;
    old.edge.delete(i);
  }
  dirty.add(i);
  for (const d of dirs) dirty.add(i + d);
  owners[i] = r.id;
  r.area++;
}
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
        claim(i, r);
    }
  }
for (let i = 0; i < N; i++) frontier(i);
export function rates(r) {
  const [farms, towns, markets, posts] = r.build,
    civ = r.pop - r.army,
    cap = 6500 + r.area * 3 + towns * 5000;
  const labor = Math.min(1, civ / (2500 + 800 * (farms + markets + towns)));
  const taxes = Math.round((civ * r.tax) / 2000),
    trade = Math.round(markets * 26 * labor),
    upkeep = Math.round(r.army * 0.013);
  const gold = taxes + trade - upkeep;
  const food = Math.round(
    (farms * 45 + r.area * 0.032) * labor - r.pop * 0.005 - r.army * 0.004,
  );
  const growth =
    r.food <= 0 && food < 0
      ? -r.pop * 0.025
      : r.pop > cap
        ? -(r.pop - cap) * 0.07
        : (65 + towns * 15 + r.area * 0.009) *
          (1 - r.tax / 55) *
          Math.min(1, (cap - r.pop) / 1000);
  const draft = Math.round(
    Math.max(-100, Math.min(52 + 35 * posts, (r.pop * r.levy) / 100 - r.army)),
  );
  return {
    labor,
    taxes,
    trade,
    upkeep,
    gold,
    food,
    growth: Math.round(growth),
    cap,
    draft,
  };
}
export let notice = "",
  day = 0,
  end = "";
export function start(r, target, share) {
  if (!r.area || r.wave || !land[target] || owners[target] === r.id)
    return false;
  const budget = Math.floor(r.army * share);
  if (budget < 10) return false;
  if (!owners[target] && overseas(r, target)) {
    if (r.gold < 350) return false;
    r.gold -= 350;
    claim(target, r);
    frontier(target);
  }
  if (owners[target] === r.id) {
    r.wave = { target, enemy: 0, budget };
    return true;
  }
  const valid = [...r.edge].some(
    (i) =>
      islands[i] === islands[target] &&
      dirs.some((d) => land[i + d] && owners[i + d] === owners[target]),
  );
  if (!valid) return false;
  r.wave = { target, enemy: owners[target], budget };
  return true;
}
// Keep one advancing front per order. Refresh the candidate border once per day.
function front(r, target, enemy) {
  const candidates = new Set();
  for (let i of r.edge)
    if (islands[i] === islands[target])
      for (let d of dirs)
        if (land[i + d] && owners[i + d] === enemy) candidates.add(i + d);
  const dist = (i) =>
    ((i % W) - (target % W)) ** 2 + (((i / W) | 0) - ((target / W) | 0)) ** 2;
  return [...candidates].sort((a, b) => dist(b) - dist(a));
}
function attack(r) {
  const wave = r.wave;
  if (!wave) return;
  const { target, enemy } = wave,
    other = realms[enemy - 1];
  if (!wave.border?.length || wave.age >= hz) {
    wave.border = front(r, target, enemy);
    wave.age = 0;
  }
  wave.age++;
  const cells = [];
  while (wave.border.length && cells.length < 10) {
    const i = wave.border.pop();
    if (owners[i] === enemy && dirs.some((d) => owners[i + d] === r.id))
      cells.push(i);
  }
  const density = other?.area ? Math.min(4, other.army / other.area) : 0;
  let cost = other ? 1.2 + density * (1 + 0.12 * other.build[3]) : 0.24;
  const count = Math.min(
    10,
    cells.length,
    Math.floor(Math.min(wave.budget, r.army) / cost),
  );
  if (count <= 0) {
    r.wave = null;
    return;
  }
  const spent = count * cost + (wave.fraction || 0);
  let losses = Math.floor(spent);
  wave.fraction = spent - losses;
  wave.budget -= losses;
  r.army -= losses;
  r.pop -= losses;
  if (other) {
    if (other === player && !wave.warned)
      notice = r.name + " is attacking your realm!";
    wave.warned = true;
    let killed = Math.min(other.army, Math.ceil(count * (0.75 + density)));
    other.army -= killed;
    other.pop -= killed;
  }
  for (let i of cells.slice(0, count)) {
    claim(i, r);
    frontier(i);
    for (let d of dirs) frontier(i + d);
  }
  if (other && owners[other.y * W + other.x] !== enemy) {
    notice = r.name + " captured " + other.name;
    r.gold += Math.floor(other.gold / 2);
    r.pop += Math.floor(other.pop / 3);
    for (let i = 0; i < N; i++) if (owners[i] === enemy) claim(i, r);
    for (let i = 0; i < N; i++) frontier(i);
    other.wave = null;
    r.wave = null;
  }
}
export let steps = 0;
// Carry partial units across steps so rounding never multiplies a daily rate.
function accrue(r, key, rate, min = 0) {
  const units = r.remainder[key] + rate;
  r.remainder[key] = units % hz;
  r[key] = Math.max(min, r[key] + Math.trunc(units / hz));
}
export function tick() {
  steps++;
  const daily = steps % hz === 0;
  if (daily) day++;
  notice = "";
  for (let r of realms)
    if (r.area) {
      const { gold, food, growth, draft } = rates(r);
      accrue(r, "gold", gold);
      accrue(r, "food", food);
      accrue(r, "pop", growth, 100);
      accrue(r, "army", !r.gold || !r.food ? -100 : draft);
      r.army = Math.min(r.army, Math.floor(r.pop * 0.85));
      if (daily && r !== player) {
        if (day % 14 === 0 && r.gold > 700) {
          let k =
            food < 10
              ? 0
              : rates(r).cap - r.pop < 1500
                ? 1
                : rand() < 0.45
                  ? 2
                  : 3;
          if (r.gold >= price(r, k)) {
            r.gold -= price(r, k);
            r.build[k]++;
          }
        }
        if (
          !r.wave &&
          day > 4 &&
          rand() <
            (difficulty === "Relaxed"
              ? 0.08
              : difficulty === "Veteran"
                ? 0.38
                : 0.18)
        ) {
          let options = [...r.edge].flatMap((i) =>
            dirs.map((d) => i + d).filter((j) => land[j] && owners[j] !== r.id),
          );
          let empty = options.filter((i) => !owners[i]);
          if (empty.length && rand() < (difficulty === "Veteran" ? 0.65 : 0.9))
            options = empty;
          if (options.length)
            start(r, options[Math.floor(rand() * options.length)], 0.22);
        }
      }
      attack(r);
    }
  if (!player.area) end = "Your capital has fallen";
  else if (
    realms.filter((r) => r.area).length === 1 ||
    player.area >= (total * goal) / 100
  )
    end = "Victory • The islands are yours";
}

// LAN clients only apply authoritative state. Tile messages pack the realm in four low bits.
const initial = params.has("lan") ? owners.slice() : null;
const names = realms.map((r) => r.name);
export function syncTiles(tiles, reset = false) {
  if (reset)
    for (let i = 0; i < N; i++)
      if (owners[i] !== initial[i]) setTile(i, initial[i]);
  for (const n of tiles) setTile(n >> 4, n & 15);
}
function setTile(i, id) {
  owners[i] = id;
  dirty.add(i);
  for (const d of dirs) dirty.add(i + d);
}
export function syncMatch(state) {
  steps = state.steps;
  day = Math.floor(steps / hz);
  syncTiles(state.tiles, state.reset);
  state.realms.forEach((data, i) => {
    const seat = state.players.find((s) => s.id === i + 1);
    // The browser HUD follows one front; the shared host sends an array.
    Object.assign(realms[i], data, {
      name: seat?.name || names[i],
      wave: data.waves?.[0] ?? data.wave ?? null,
    });
  });
  end = state.winner ? realms[state.winner - 1].name + " wins" : "";
}
