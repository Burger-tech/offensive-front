import "./style.css";
import "@fontsource/inter/latin-500.css";
import "@fontsource/inter/latin-700.css";
import "@fontsource/cinzel/latin-800.css";
import {
  createElement,
  Sun,
  Pause,
  Play,
  Settings,
  Trophy,
  ChevronDown,
  ChevronUp,
  Plus,
  Minus,
  LocateFixed,
  MousePointer2,
  Flag,
  Layers,
  CircleHelp,
  Expand,
} from "lucide";
import { canvas, W, H, N, terrain, land, icon } from "./art";
import {
  owners,
  dirty,
  hz,
  goal,
  difficulty,
  steps,
  realms,
  player,
  syncTiles,
  syncMatch,
  rates,
  day,
  start,
  tick,
  notice,
  end,
  dirs,
  total,
  buildings,
  price,
  overseas,
} from "./game";
const $ = (id) => document.getElementById(id),
  svg = (i) => createElement(i).outerHTML,
  fmt = (n) => Math.round(n).toLocaleString("en-US"),
  signed = (n) => (n >= 0 ? "+" : "") + fmt(n);
const map = $("map"),
  ctx = map.getContext("2d"),
  overlay = canvas(W, H),
  dialog = document.querySelector("dialog");
let p = player,
  socket,
  room,
  seat,
  reconnect,
  joining = false;
const pages = import.meta.env.MODE === "pages";
const lan = !pages && new URLSearchParams(location.search).has("lan");
const downloads = "https://github.com/Burger-tech/offensive-front/releases/latest";
const settings = {
  labels: true,
  armies: true,
  orders: true,
  political: false,
  ...JSON.parse(localStorage.getItem("front-layers") || "{}"),
};
const initialZoom = () => (innerWidth < 741 ? 3 : 1.45);
let zoom = initialZoom(),
  cx = p.x,
  cy = p.y,
  scale,
  ox,
  oy,
  paused = true,
  speed = 1,
  tab = "conquer",
  collapsed = innerWidth < 741,
  message = "",
  until = 0;
function paint() {
  for (const i of dirty) {
    const x = i % W,
      y = (i / W) | 0,
      r = realms[owners[i] - 1];
    overlay.clearRect(x, y, 1, 1);
    if (r) {
      overlay.fillStyle =
        r.color + (dirs.some((d) => owners[i + d] !== r.id) ? "ff" : "bb");
      overlay.fillRect(x, y, 1, 1);
    }
  }
  dirty.clear();
  draw();
}
function draw() {
  scale = Math.min(innerWidth / W, innerHeight / H) * zoom;
  ox = innerWidth / 2 - cx * scale;
  oy = innerHeight / 2 - cy * scale;
  ctx.imageSmoothingEnabled = false;
  ctx.fillStyle = "#16527a";
  ctx.fillRect(0, 0, innerWidth, innerHeight);
  for (let x = ox; x > 0; x -= 12 * scale)
    ctx.drawImage(
      terrain.canvas,
      0,
      0,
      24,
      H * 2,
      x - 12 * scale,
      oy,
      12 * scale + 1,
      H * scale,
    );
  for (let x = ox + W * scale; x < innerWidth; x += 12 * scale)
    ctx.drawImage(
      terrain.canvas,
      0,
      0,
      24,
      H * 2,
      x - 1,
      oy,
      12 * scale + 1,
      H * scale,
    );
  ctx.drawImage(terrain.canvas, ox, oy, W * scale, H * scale);
  if (settings.political) {
    ctx.fillStyle = "#16293899";
    ctx.fillRect(0, 0, innerWidth, innerHeight);
  }
  ctx.drawImage(overlay.canvas, ox, oy, W * scale, H * scale);
  for (let [a, b] of [
    [58, 169],
    [404, 90],
    [413, 211],
    [68, 99],
    [107, 264],
    [334, 37],
    [448, 138],
    [31, 221],
  ]) {
    a *= 2;
    b *= 2;
    if (land[a + b * W]) continue;
    ctx.save();
    ctx.translate(ox + a * scale, oy + b * scale);
    ctx.scale(scale * 0.7, scale * 0.7);
    const block = (color, x, y, w, h) => {
      ctx.fillStyle = color;
      ctx.fillRect(x, y, w, h);
    };
    block("#98e3e4", -7, 3, 16, 1);
    block("#492e30", -6, 1, 13, 2);
    block("#734128", -7, 0, 15, 2);
    block("#e49d49", -6, 0, 13, 1);
    block("#633c2a", 0, -12, 1, 12);
    for (let k = 0; k < 8; k++) {
      block("#fff4ce", -1 - (k >> 1), k - 10, 1 + (k >> 1), 1);
      block("#e1dabf", 1, k - 10, 1 + (k >> 1), 1);
    }
    block("#f05949", 1, -12, 4, 2);
    ctx.restore();
  }
  ctx.textAlign = "center";
  ctx.lineJoin = "round";
  for (let r of realms)
    if (r.area) {
      let x = ox + r.x * scale,
        y = oy + r.y * scale,
        s = Math.min(1.35, Math.max(0.42, scale / 2.35));
      ctx.save();
      ctx.translate(x, y);
      ctx.scale(s, s);
      ctx.drawImage(r.flag, -32, -52, 64, 64);
      function label(str, size, y, color) {
        ctx.font = "700 " + size + "px Inter, sans-serif";
        ctx.lineWidth = 4;
        ctx.strokeStyle = "#172134";
        ctx.strokeText(str, 0, y);
        ctx.fillStyle = color;
        ctx.fillText(str, 0, y);
      }
      if (settings.labels && scale > 0.8)
        label(r === p ? "You" : r.name, 17, 29, "white");
      if (settings.armies && scale > 0.8) label(fmt(r.army), 14, 46, "#fff5cf");
      ctx.restore();
    }
  for (const r of realms)
    if (settings.orders && r.wave && (r === p || r.wave.enemy === p.id)) {
      let i = r.wave.target,
        x = ox + (i % W) * scale,
        y = oy + ((i / W) | 0) * scale;
      ctx.strokeStyle = r === p ? "white" : "#ff4242";
      ctx.lineWidth = 2;
      ctx.lineDashOffset = -steps % 11;
      ctx.setLineDash([5, 6]);
      ctx.beginPath();
      ctx.moveTo(ox + r.x * scale, oy + r.y * scale);
      ctx.lineTo(x, y);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.beginPath();
      ctx.arc(x, y, 9, 0, Math.PI * 2);
      ctx.stroke();
    }
  drawMini();
}
const mini = $("mini"),
  mc = mini.getContext("2d");
function drawMini() {
  if (!mini.offsetWidth) return;
  mc.drawImage(terrain.canvas, 0, 0, 384, 240);
  mc.drawImage(overlay.canvas, 0, 0, 384, 240);
  for (const r of realms)
    if (r.area) {
      mc.fillStyle = r.color;
      mc.fillRect(r.x * 0.4 - 5, r.y * 0.4 - 5, 10, 10);
      mc.strokeStyle = r === p ? "white" : "#101a2c";
      mc.lineWidth = 2;
      mc.strokeRect(r.x * 0.4 - 5, r.y * 0.4 - 5, 10, 10);
    }
  mc.strokeStyle = "white";
  mc.lineWidth = 3;
  mc.strokeRect(
    (-ox * 0.4) / scale,
    (-oy * 0.4) / scale,
    (innerWidth * 0.4) / scale,
    (innerHeight * 0.4) / scale,
  );
}
function focusAt(x, y, z = zoom) {
  cx = x;
  cy = y;
  zoom = z;
  bound();
}
mini.onpointerdown = (e) => {
  mini.setPointerCapture(e.pointerId);
  moveMini(e);
};
mini.onpointermove = (e) => {
  if (mini.hasPointerCapture(e.pointerId)) moveMini(e);
};
function moveMini(e) {
  const box = mini.getBoundingClientRect();
  focusAt(
    ((e.clientX - box.left) * W) / box.width,
    ((e.clientY - box.top) * H) / box.height,
    Math.max(zoom, 1.6),
  );
}
$("overview").onclick = () => focusAt(W / 2, H / 2, 1);
function resize() {
  const d = devicePixelRatio;
  map.width = innerWidth * d;
  map.height = innerHeight * d;
  map.style.width = innerWidth + "px";
  map.style.height = innerHeight + "px";
  ctx.scale(d, d);
  bound();
}
function bound() {
  let s = Math.min(innerWidth / W, innerHeight / H) * zoom;
  let w = innerWidth / s / 2,
    h = innerHeight / s / 2;
  cx = w > W / 2 ? W / 2 : Math.max(w, Math.min(W - w, cx));
  cy = h > H / 2 ? H / 2 : Math.max(h, Math.min(H - h, cy));
  draw();
}
function magnify(f, x = innerWidth / 2, y = innerHeight / 2) {
  let next = Math.min(9, Math.max(1, zoom * f));
  cx += ((x - innerWidth / 2) / scale) * (1 - zoom / next);
  cy += ((y - innerHeight / 2) / scale) * (1 - zoom / next);
  zoom = next;
  bound();
}
map.onwheel = (e) =>
  magnify(e.deltaY < 0 ? 1.15 : 1 / 1.15, e.clientX, e.clientY);
let drag, pinch;
const touches = new Map();
function distance() {
  const [a, b] = [...touches.values()];
  return Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
}

map.onpointerdown = (e) => {
  map.setPointerCapture(e.pointerId);
  touches.set(e.pointerId, e);
  if (touches.size > 1) {
    drag = null;
    pinch = distance();
    return;
  }

  drag = { x: e.clientX, y: e.clientY, cx, cy };
};
map.onpointermove = (e) => {
  if (touches.has(e.pointerId)) touches.set(e.pointerId, e);
  if (touches.size === 2) {
    const [a, b] = [...touches.values()],
      next = distance();
    if (pinch && next)
      magnify(
        next / pinch,
        (a.clientX + b.clientX) / 2,
        (a.clientY + b.clientY) / 2,
      );
    pinch = next;
    return;
  }
  if (!drag) return;
  let dx = e.clientX - drag.x,
    dy = e.clientY - drag.y;
  if (Math.hypot(dx, dy) > 4) drag.moved = true;
  if (drag.moved) {
    cx = drag.cx - dx / scale;
    cy = drag.cy - dy / scale;
    bound();
  }
};
map.onpointercancel = (e) => {
  touches.delete(e.pointerId);
  drag = null;
};
map.onpointerup = (e) => {
  touches.delete(e.pointerId);
  let tap = drag && !drag.moved;
  drag = null;
  if (!tap) return;
  if (tab !== "conquer") {
    openTab("conquer");
    return;
  }
  if (
    e.clientY < oy ||
    e.clientY >= oy + H * scale ||
    e.clientX < ox ||
    e.clientX >= ox + W * scale
  )
    return;
  const i =
    Math.floor((e.clientX - ox) / scale) +
    Math.floor((e.clientY - oy) / scale) * W;
  if (!land[i]) return toast("Choose land along your border");
  if (owners[i] === p.id)
    return toast("This is your realm. Select land beyond the border.");
  const previous = p.wave;

  if ((p.army * $("force").value) / 100 < 10)
    return toast("Commit at least 10 troops to advance");
  if (!owners[i] && overseas(p, i)) {
    if (p.gold < 350) return toast("Sea expeditions require 350 gold");
    if (!confirm("Send an expedition to this island for 350 gold?")) return;
  }
  if (lan) return send("attack", i, +$("force").value);
  p.wave = null;
  if (!start(p, i, $("force").value / 100)) {
    p.wave = previous;
    return toast("Choose a neighboring realm or unclaimed land");
  }

  paused = false;
  until = 0;
  update();
  draw();
};
function toast(t) {
  message = t;
  until = Date.now() + 2700;
  hint();
}
const flagSvg = svg(Flag),
  pointerSvg = svg(MousePointer2);
function hint() {
  if (lan && !p.area) {
    $("hint").textContent = "Capital lost · Spectating";
    return;
  }
  if (lan && paused && !p.wave) {
    $("hint").textContent =
      room?.host === seat ? "Paused · Press Space to resume" : "Paused by host";
    return;
  }
  $("hint").innerHTML =
    (p.wave ? flagSvg : pointerSvg) +
    (Date.now() < until
      ? message
      : p.wave
        ? (paused ? "Paused · " : "") +
          (p.wave.enemy
            ? "Attacking " + realms[p.wave.enemy - 1].name
            : "Expanding") +
          " · " +
          fmt(p.wave.budget) +
          " troops left · Recall"
        : !day
          ? "Click unclaimed land to expand your realm"
          : paused
            ? "Paused · Press Space to resume"
            : "Select land to expand or attack");
  $("hint").style.cursor = p.wave ? "pointer" : "default";
}
$("hint").onclick = () => {
  if (lan) return send("recall");
  p.wave = null;
  until = 0;
  hint();
  draw();
};
$("crown").innerHTML = icon("crown");
for (let id of ["conquer", "build", "economy"]) {
  $(id).insertAdjacentHTML("afterbegin", icon(id));
  $(id).onclick = () => openTab(tab === id ? "conquer" : id);
}
function openTab(id) {
  tab = id;
  for (let i of ["conquer", "build", "economy"])
    $(i).classList.toggle("active", id === i);
  const sheet = $("sheet");
  sheet.hidden = id === "conquer";
  if (id === "build") {
    sheet.innerHTML =
      "<h2>Develop your realm</h2>" +
      buildings
        .map(
          ([name, cost, desc], i) =>
            '<button><div style="width:100%"><b>' +
            price(p, i) +
            " gold</b>" +
            name +
            " × " +
            p.build[i] +
            "<small>" +
            desc +
            "</small></div></button>",
        )
        .join("") +
      '<small id="feedback"></small>';
    [...sheet.querySelectorAll("button")].forEach(
      (b, i) =>
        (b.onclick = () => {
          let [name] = buildings[i],
            cost = price(p, i);
          if (p.gold < cost) {
            $("feedback").textContent =
              "Need " + fmt(cost - p.gold) + " more gold";
            return;
          }
          if (lan) return send("build", i);
          p.gold -= cost;
          p.build[i]++;
          openTab(id);
          $("feedback").textContent = name + " built";
          update();
        }),
    );
  }
  if (id === "economy") {
    sheet.innerHTML =
      '<h2>Realm economy</h2><div id="report"></div>' +
      [
        ["tax", "Tax rate", 50],
        ["levy", "Target military share", 75],
      ]
        .map(
          ([k, name, max]) =>
            '<label><b id="' +
            k +
            'Val"></b>' +
            name +
            '<input type="range" id="' +
            k +
            '" value="' +
            p[k] +
            '" min="0" max="' +
            max +
            '"></label>',
        )
        .join("") +
      '<small>Higher taxes slow growth. Soldiers leave the workforce and consume extra food and gold. Shortages cause desertion.</small><button id="buy">Buy 500 food for 250 gold</button><button id="sell">Sell 500 food for 150 gold</button><small id="feedback"></small>';
    for (let k of ["tax", "levy"])
      $(k).oninput = () => {
        if (lan) return send(k, +$(k).value);
        p[k] = +$(k).value;
        update();
      };
    $("buy").onclick = () => trade(-250, 500);
    $("sell").onclick = () => trade(150, -500);
    update();
  }
  if (!sheet.hidden) {
    sheet
      .querySelector("h2")
      .insertAdjacentHTML(
        "beforeend",
        '<button id="dismiss" aria-label="Close">×</button>',
      );
    $("dismiss").onclick = () => openTab("conquer");
  }
}
function trade(g, f) {
  if (p.gold + g < 0 || p.food + f < 0) {
    $("feedback").textContent = "Insufficient resources";
    return;
  }
  if (lan) return send(g < 0 ? "buy" : "sell");
  p.gold += g;
  p.food += f;
  $("feedback").textContent = "Trade complete";
  update();
}
let lastRanking = "";
const icons = ["coin", "grain", "people", "troops"].map(icon);
function update() {
  const a = rates(p);
  const stats = [
    ["Gold", p.gold, a.gold],
    ["Food", p.food, a.food],
    ["Population", p.pop, a.growth],
    ["Troops", p.army, !p.food || !p.gold ? -100 : a.draft],
  ];
  if (!$("stats").children.length)
    $("stats").innerHTML = stats
      .map(
        ([key], i) =>
          '<div class="stat" title="' +
          key +
          ' · daily change">' +
          icons[i] +
          "<div><span></span><small></small></div></div>",
      )
      .join("");
  stats.forEach(([, v, d], i) => {
    const node = $("stats").children[i].lastElementChild;
    node.firstElementChild.textContent = fmt(v);
    node.lastElementChild.textContent = signed(d) + "/day";
    node.lastElementChild.style.color = d < 0 ? "#fa9388" : "";
  });
  if ($("time").dataset.day !== String(day)) {
    $("time").dataset.day = day;
    $("time").innerHTML = svg(Sun) + " Day " + (day + 1);
  }
  if ($("pause").dataset.paused !== String(paused)) {
    $("pause").dataset.paused = paused;
    $("pause").innerHTML = svg(paused ? Play : Pause);
  }
  if ($("toggle").dataset.collapsed !== String(collapsed)) {
    $("toggle").dataset.collapsed = collapsed;
    $("toggle").innerHTML =
      svg(Trophy) + " Realms " + svg(collapsed ? ChevronDown : ChevronUp);
  }
  $("list").hidden = collapsed;
  $("goal").innerHTML =
    "Control <b>" +
    ((100 * p.area) / total).toFixed(1) +
    "% / " +
    goal +
    "%</b><progress max=" +
    goal +
    " value=" +
    (100 * p.area) / total +
    "></progress>";
  const ranking = realms
    .filter((r) => r.area)
    .sort((a, b) => b.area - a.area)
    .map(
      (r, i) =>
        '<button title="Locate capital" data-id="' +
        r.id +
        '" class="row ' +
        (r === p ? "you" : "") +
        '"><small>' +
        (i + 1) +
        '</small><i style="background:' +
        r.color +
        '"></i>' +
        (r === p ? "You" : r.name) +
        "<span>" +
        ((r.area / total) * 100).toFixed(1) +
        "%</span></button>",
    )
    .join("");
  if (lastRanking !== ranking) {
    $("list").innerHTML = ranking;
    lastRanking = ranking;
  }
  $("percent").textContent = $("force").value + "%";
  $("sent").textContent =
    fmt(Math.floor((p.army * $("force").value) / 100)) + " troops";
  if (tab === "economy") {
    $("report").innerHTML =
      "Civilians <b>" +
      fmt(p.pop - p.army) +
      "</b><br>Population capacity <b>" +
      fmt(a.cap) +
      "</b><br>Land held <b>" +
      fmt(p.area) +
      "</b><br>Workforce coverage <b>" +
      Math.round(a.labor * 100) +
      "%</b><br>Daily gold <b>" +
      signed(a.gold) +
      "</b><small>Taxes +" +
      a.taxes +
      " · Trade +" +
      a.trade +
      " · Upkeep −" +
      a.upkeep +
      "</small><hr>";
    for (let k of ["tax", "levy"]) $(k + "Val").textContent = p[k] + "%";
  }
  hint();
}
$("force").oninput = update;
$("toggle").onclick = () => {
  collapsed = !collapsed;
  update();
};
$("plus").innerHTML = svg(Plus);
$("minus").innerHTML = svg(Minus);
$("home").innerHTML = svg(LocateFixed);
$("plus").onclick = () => magnify(1.25);
$("minus").onclick = () => magnify(0.8);
$("home").onclick = () => {
  zoom = Math.max(initialZoom(), 2);
  cx = p.x;
  cy = p.y;
  bound();
};
$("pause").onclick = () => {
  if (lan) return send("pause");
  paused = !paused;
  update();
};
$("speed").onclick = () => {
  if (lan) return send("speed");
  speed = speed === 4 ? 1 : speed * 2;
  $("speed").textContent = speed + "×";
};
$("gear").innerHTML = svg(Settings);
$("list").onclick = (e) => {
  const id = e.target.closest("button")?.dataset.id;
  if (!id) return;
  const r = realms[id - 1];
  focusAt(r.x, r.y, Math.max(2, zoom));
  if (innerWidth < 741) {
    collapsed = true;
    update();
  }
};
$("stats").onclick = () => openTab("economy");
$("layers").innerHTML = svg(Layers);
$("help").innerHTML = svg(CircleHelp);
$("overview").innerHTML = svg(Expand);
function panel(title, body) {
  dialog.innerHTML =
    '<button id="close" aria-label="Close">×</button><h2>' +
    title +
    "</h2>" +
    body;
  if (!dialog.open) dialog.showModal();
  $("close").onclick = () => (end ? menu() : dialog.close());
}
function menu() {
  if (lan) return lobby();
  panel(
    end || "Offensive Front",
    "<small>THE SHATTERED ISLES &nbsp; / &nbsp; DAY " +
      (day + 1) +
      "</small><p>" +
      difficulty +
      " · " +
      realms.filter((r) => r.area).length +
      " realms left · " +
      ((100 * p.area) / total).toFixed(1) +
      "% held</p>" +
      (!end
        ? '<button class="primary" id="resume">' +
          svg(Play) +
          "Return to map</button>"
        : "") +
      '<button id="new">' +
      svg(Flag) +
      'New match</button><button id="view">' +
      svg(Layers) +
      'Map settings</button><button id="guide">' +
      svg(CircleHelp) +
      "How to play</button>",
  );
  if (!end) $("resume").onclick = () => dialog.close();
  else $("close").hidden = true;
  $("view").onclick = layers;
  $("guide").onclick = guide;
  if (pages) {
    $("new").insertAdjacentHTML(
      "beforebegin",
      `<p>Browser edition · Single player<br><a href="${downloads}" target="_blank" rel="noopener">Windows edition with LAN multiplayer ↗</a></p>`,
    );
  } else {
    $("new").insertAdjacentHTML(
      "beforebegin",
      '<button id="multi">LAN multiplayer</button>',
    );
    $("multi").onclick = joinForm;
  }
  $("new").onclick = setup;
}
function setup() {
  const select = (key, title, values, current) =>
    "<label>" +
    title +
    '<select id="' +
    key +
    '">' +
    values
      .map(
        (v) =>
          "<option " +
          (v === current ? "selected" : "") +
          ">" +
          v +
          "</option>",
      )
      .join("") +
    "</select></label>";
  panel(
    "New match",
    select("count", "Realms including you", [6, 10, 14], realms.length) +
      select(
        "difficulty",
        "AI difficulty",
        ["Relaxed", "Standard", "Veteran"],
        difficulty,
      ) +
      select("target", "Land needed for victory (%)", [30, 55, 75], goal) +
      '<p>Difficulty changes how often opponents expand and attack. Starting a match replaces this game.</p><button class="primary" id="launch">Start match</button><button id="back">Back</button>',
  );
  $("launch").onclick = () =>
    (location.search = new URLSearchParams({
      count: $("count").value,
      difficulty: $("difficulty").value,
      goal: $("target").value,
    }));
  $("back").onclick = menu;
}
function layers() {
  panel(
    "Map settings",
    Object.entries({
      labels: "Realm names",
      armies: "Troop counts",
      orders: "Order routes",
      political: "Dim terrain",
    })
      .map(
        ([k, title]) =>
          "<label>" +
          title +
          '<input type="checkbox" id="' +
          k +
          '" ' +
          (settings[k] ? "checked" : "") +
          "></label>",
      )
      .join("") + '<button id="back">Game menu</button>',
  );
  for (const k of Object.keys(settings))
    $(k).onchange = () => {
      settings[k] = $(k).checked;
      localStorage.setItem("front-layers", JSON.stringify(settings));
      draw();
    };
  $("back").onclick = menu;
}
function guide() {
  panel(
    "How to play",
    "<p>Hold " +
      goal +
      '% of the land or capture every rival capital. Protect your castle.</p><p>Click unclaimed land to expand. Attack rivals when your borders touch. The slider limits troop losses per order. Click another target to redirect, or use Recall to stop. An offshore landing costs 350 gold.</p><p>Build farms and markets for supplies. Towns increase population capacity. Barracks improve recruitment and defense. Economy lets you trade, tax civilians and set the military share.</p><small>Space · Pause or resume<br>1 / 2 / 3 · Conquer / Build / Economy<br>R · Recall troops &nbsp; H · Home &nbsp; M · World<br>Drag or use arrows to pan. Scroll to zoom. Choose a realm in the standings to find its capital.</small><button id="back">Game menu</button>',
  );
  $("back").onclick = menu;
}
dialog.oncancel = (e) => {
  if (end || (lan && !room?.started)) e.preventDefault();
};
$("gear").onclick = menu;
$("layers").onclick = layers;
$("help").onclick = guide;
onkeydown = (e) => {
  if (dialog.open) return;
  if (e.key === "Escape") {
    if (tab === "conquer") menu();
    else openTab("conquer");
    return;
  }
  if (e.target.type === "range" && e.key.startsWith("Arrow")) return;
  const keys = {
    " ": "pause",
    1: "conquer",
    2: "build",
    3: "economy",
    m: "overview",
    h: "home",
    r: "hint",
    "+": "plus",
    "-": "minus",
  };
  const id = keys[e.key.toLowerCase()];
  if (id) {
    e.preventDefault();
    if (!e.repeat) $(id).click();
  }
  const pan = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  }[e.key];
  if (pan) {
    e.preventDefault();
    focusAt(cx + (pan[0] * 75) / scale, cy + (pan[1] * 75) / scale);
  }
};
onresize = resize;
resize();
paint();
document.fonts.ready.then(draw);
openTab("conquer");
update();
let previous = performance.now(),
  elapsed = 0,
  alertTimer;
function frame(now) {
  const dt = Math.max(0, Math.min(200, now - previous));
  previous = now;
  if (until && Date.now() > until) {
    until = 0;
    hint();
  }
  if (!lan && !paused && !dialog.open && !end && !document.hidden) {
    elapsed += dt * speed;
    const before = steps;
    while (elapsed >= 1000 / hz && !end) {
      elapsed -= 1000 / hz;
      tick();
      if (notice) {
        $("alert").hidden = false;
        $("alert").textContent = notice;
        clearTimeout(alertTimer);
        alertTimer = setTimeout(() => ($("alert").hidden = true), 3000);
      }
    }
    if (steps !== before) {
      paint();
      update();
      if (end) menu();
    }
  }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);

function send(key, a, b) {
  if (socket?.readyState === WebSocket.OPEN)
    socket.send(JSON.stringify({ key, a, b }));
}
let invitation = location.origin + "/?lan=1";
function solo() {
  sessionStorage.removeItem("lan-token");
  location.href = "/";
}
function joinForm(error = "") {
  panel(
    "LAN multiplayer",
    '<p>Join the shared game on this network. The first player hosts the lobby. Up to 14 players can join.</p><form id="join"><input id="nickname" required autocomplete="off" maxlength="14" pattern="[A-Za-z0-9 _\\-]+" placeholder="Player name" aria-label="Player name"><small id="problem"></small><button class="primary">Join lobby</button></form><button id="cancel">Single player</button>',
  );
  $("nickname").value = localStorage.getItem("lan-name") || "";
  $("nickname").focus();
  $("problem").textContent = error;
  $("join").onsubmit = (e) => {
    e.preventDefault();
    const name = $("nickname").value.trim();
    if (!name) return;
    if (!lan && steps && !confirm("Leave this single-player match?")) return;
    localStorage.setItem("lan-name", name);
    sessionStorage.setItem("joining", "yes");
    if (!lan) location.href = invitation;
    else connect();
  };
  $("cancel").onclick = $("close").onclick = () =>
    lan ? solo() : dialog.close();
}
function lobby() {
  if (!room) return joinForm();
  const host = seat === room.host,
    online = room.players.filter((s) => s.online).length;
  panel(
    end || "LAN multiplayer",
    '<small id="online"></small><p>Share this link with players on the same network.</p><span id="invite"></span><div id="roster"></div>' +
      (room.started && !end
        ? '<button class="primary" id="resume">Return to match</button>'
        : "") +
      (host && !room.started
        ? '<button class="primary" id="launch">Start match</button>'
        : "") +
      (!room.started
        ? "<small>Two players are needed to start. AI controls open realms. Players can join mid-match.</small>"
        : "<small>Only the host can pause or change speed. The match continues while menus are open.</small>") +
      (host && room.started
        ? '<button id="reset">Return everyone to lobby</button>'
        : "") +
      '<button id="leave">Leave multiplayer</button>',
  );
  $("invite").textContent = invitation;
  $("close").hidden = !room.started || !!end;
  if ($("resume")) $("resume").onclick = () => dialog.close();
  if ($("launch")) {
    $("launch").disabled = online < 2;
    $("launch").onclick = () => send("start");
  }
  if ($("reset"))
    $("reset").onclick = () => {
      if (end || confirm("End this match for everyone?")) send("reset");
    };
  $("leave").onclick = solo;
  $("online").textContent =
    online +
    " / 14 online · " +
    (host ? "You are hosting" : room.started ? "In match" : "Waiting for host");
  for (const s of room.players) {
    const row = document.createElement("div");
    row.innerHTML = "<i></i><span></span><small></small>";
    row.firstChild.style.background = realms[s.id - 1].color;
    row.children[1].textContent = s.name + (s.id === seat ? " (you)" : "");
    row.lastChild.textContent = !s.online
      ? "Offline"
      : s.id === room.host
        ? "Host"
        : "Joined";
    $("roster").append(row);
  }
}
function connect() {
  clearTimeout(reconnect);
  sessionStorage.removeItem("joining");
  joining = true;
  panel("Connecting…", '<button id="cancel">Leave multiplayer</button>');
  $("close").onclick = $("cancel").onclick = solo;
  const ws = (socket = new WebSocket("ws://" + location.host + "/ws"));
  ws.onopen = () =>
    ws.send(
      JSON.stringify({
        name: localStorage.getItem("lan-name"),
        token: sessionStorage.getItem("lan-token"),
      }),
    );
  ws.onmessage = (e) => {
    if (socket !== ws) return;
    const msg = JSON.parse(e.data);
    if (msg.error) {
      if (joining) {
        socket = null;
        ws.close();
        joinForm(msg.error);
      } else if ($("feedback") && !$("sheet").hidden)
        $("feedback").textContent = msg.error;
      else toast(msg.error);
      return;
    }
    if (msg.id) {
      if (
        msg.invite &&
        ["127.0.0.1", "localhost", "[::1]"].includes(location.hostname)
      )
        invitation = msg.invite;
      seat = msg.id;
      p = realms[seat - 1];
      sessionStorage.setItem("lan-token", msg.token);
      syncTiles(msg.snapshot, true);
      focusAt(p.x, p.y, initialZoom());
      return;
    }
    const old = room,
      build = p.build.join(),
      gold = p.gold;
    room = msg;
    syncMatch(room);
    paused = room.paused;
    speed = room.speed;
    $("speed").textContent = speed + "×";
    $("speed").disabled = $("pause").disabled = seat !== room.host;
    $("lan").textContent =
      "LAN · " + room.players.filter((s) => s.online).length;
    if (
      joining ||
      room.reset ||
      old?.started !== room.started ||
      old?.winner !== room.winner
    ) {
      if (room.started && !end) dialog.close();
      else lobby();
      openTab("conquer");
    } else if (
      dialog.open &&
      $("roster") &&
      (room.host !== old.host ||
        JSON.stringify(room.players) !== JSON.stringify(old.players))
    )
      lobby();
    if (tab === "build" && build !== p.build.join()) {
      openTab("build");
      $("feedback").textContent = "Building complete";
    }
    if (tab === "economy" && Math.abs(gold - p.gold) >= 120)
      $("feedback").textContent = "Trade complete";
    joining = false;
    paint();
    update();
  };
  ws.onclose = () => {
    if (socket !== ws) return;
    if (joining && !seat)
      return joinForm("Could not reach the game server. Try again.");
    panel(
      "Connection lost",
      "<p>Reconnecting to your realm…</p><button id='cancel'>Leave multiplayer</button>",
    );
    $("close").onclick = $("cancel").onclick = solo;
    reconnect = setTimeout(connect, 1300);
  };
}
if (pages) {
  $("lan").remove();
} else {
  $("lan").onclick = () => (lan ? lobby() : joinForm());
}
if (lan) {
  if (sessionStorage.getItem("joining") || sessionStorage.getItem("lan-token"))
    connect();
  else joinForm();
  setInterval(() => send("ping"), 10000);
}
