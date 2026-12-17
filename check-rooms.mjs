import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { readFile } from 'node:fs/promises';
import { chromium } from 'playwright';
import assert from 'node:assert/strict';

// Relay only signaling locally. Both browsers use real WebRTC and the packaged WASM.
const crossplay = process.env.FRONT_CROSSPLAY === '1';
const live = crossplay || process.env.FRONT_LIVE_ROOMS === '1';
const clients = new Map();
const errors = [];
const browser = await chromium.launch({executablePath:process.env.CHROMIUM_PATH, args:['--enable-unsafe-swiftshader','--use-angle=swiftshader','--disable-background-timer-throttling','--disable-renderer-backgrounding']});
async function player(invite) {
  const page = await browser.newPage({viewport:{width:1280,height:760}});
  page.on('pageerror', e => {console.error(e); errors.push(e.message);});
  page.on('console', msg => {if (msg.type()==='error') console.error(msg.text().slice(0,300));});
  await page.route('https://game.test/**', route => {
    const file = new URL(route.request().url()).pathname.slice(1) || 'index.html';
    return ['game.wasm','index.html','game.js','rooms.js','engine.js','peerjs.min.js'].includes(file) ? route.fulfill({path:'pages-dist/'+file}) : route.abort();
  });
  if (!live) await page.routeWebSocket('**/*', ws => {
    const id = new URL(ws.url()).searchParams.get('id');
    clients.set(id, ws);
    ws.onMessage(data => {
      const msg = JSON.parse(data);
      clients.get(msg.dst)?.send(JSON.stringify({...msg, src:id}));
    });
    ws.send(JSON.stringify({type:'OPEN'}));
  });
  if (!live) await page.addInitScript(() => {
    const RTC = window.RTCPeerConnection;
    window.RTCPeerConnection = class extends RTC {
      constructor(config) {super({...config,iceServers:[]});}
    };
  });
  // Observe the guest's authoritative snapshot without modifying the wire protocol.
  await page.route('**/game.js', async route => route.fulfill({contentType:"application/javascript",body:`
    const size = importObject.env.room_size;
    importObject.env.room_size = id => {
      const n = size(id);
      if (id === 1 && n < 0) window.lost = true;
      return n;
    };
    const read = importObject.env.room_read;
    importObject.env.room_read = (...args) => {
      read(...args);
      if (args[0] !== 1) return;
      const state = JSON.parse(new TextDecoder().decode(new Uint8Array(wasm_memory.buffer,args[1],args[2])));
      if (state.protocol === 2) return;
      window.seat = state.seat;
      window.backup = !!state.recovery;
      window.mapChoice = state.map;
      window.farm = state.realms[2].build[0];
      window.chat = state.market.chat;
      window.resigned = state.realms[2].resigned;
      window.beacon = state.market.beacons?.[2];
    };
    ${await readFile("pages-dist/game.js", "utf8")} `}));
  await page.goto(invite || 'https://game.test/');
  await page.waitForSelector('canvas[data-phase="welcome"]',{timeout:60000});
  if (!invite) {
    await page.mouse.click(300,145); // Archipelago
    await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
    await page.mouse.click(300,520);
  }
  await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
  return page;
}
function desktop(code) {
  const env = {...process.env};
  if (code) env.FRONT_TEST_JOIN = code;
  else delete env.FRONT_TEST_JOIN;
  const child = spawn('cargo', ['test','--locked','--release','--manifest-path','desktop/Cargo.toml','net::tests::browser_peer','--','--ignored','--nocapture'], {env,stdio:['ignore','pipe','inherit']});
  const exit = once(child, 'exit').then(([status]) => assert.equal(status, 0));
  return {child, exit};
}
async function buildFarm(guest) {
  await guest.keyboard.down('Control');
  await guest.mouse.click(693,395);
  await guest.waitForFunction(() => window.beacon?.[1] > 0);
  await guest.keyboard.up('Control');
  await guest.mouse.click(488,688);
  await guest.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
  await guest.mouse.click(776,281);
  await guest.waitForFunction(() => window.farm === 2);
}
try {
  const host = await player();
  await host.mouse.click(550,282);
  await host.waitForFunction(() => importObject.env.room_status() === 1);
  await host.evaluate(() => { navigator.clipboard.writeText = async text => { window.invitation = text; }; });
  await host.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
  await host.mouse.click(760,225);
  await host.waitForFunction(() => !!window.invitation);
  const invite = await host.evaluate(() => window.invitation);
  assert.match(invite,/^https:\/\/game\.test\/#join=\d{12}$/);
  if (crossplay) {
    await desktop(invite.split('=')[1]).exit;
    console.log('Desktop guest built a farm on the browser host');
    await host.close();
    const {child, exit} = desktop();
    let output = '';
    for await (const data of child.stdout) {
      output += data;
      const code = output.match(/READY (\d{12})/);
      if (!code) continue;
      const guest = await player('https://game.test/#join=' + code[1]);
      await guest.keyboard.press('Enter');
      await guest.waitForFunction(() => window.farm === 1);
      await buildFarm(guest);
      console.log('Browser guest built a farm on the desktop host');
      output = '';
    }
    await exit;
  } else {
    const guest = await player(invite);
    if (!live) assert.equal(clients.size,1);
    await guest.keyboard.press('Enter');
    await guest.waitForFunction(() => window.farm === 1, null, {timeout:60000});
    assert.deepEqual(await guest.evaluate(() => window.mapChoice), {Archipelago:1});
    // Slow CI renderers can drop the first click or keypress; retry until the host clock runs.
    const hostSteps = () => host.evaluate(() => Number(document.querySelector('canvas').dataset.steps));
    for (let attempt = 0; ; attempt++) {
      await host.mouse.click(550,580);
      await host.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
      const before = await hostSteps();
      await host.keyboard.press('Space');
      try {
        await host.waitForFunction(n => Number(document.querySelector('canvas').dataset.steps) > n + 2, before, {timeout:10000});
        break;
      } catch (e) { if (attempt === 4) throw e; }
    }
    await guest.waitForFunction(() => Number(document.querySelector('canvas').dataset.steps) > 5, null, {timeout:60000});
    console.log('Guest clock advanced with host');
    await buildFarm(guest);
    const frame = () => guest.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
    await guest.keyboard.press('Enter');
    await frame();
    await guest.mouse.click(470,236); // Need gold
    await guest.waitForFunction(() => window.chat?.some(m => m.sender === 2 && m.text === 'Need gold'));
    if (!live) {
      assert.equal(await guest.evaluate(() => window.backup), true);
      await guest.evaluate(() => importObject.env.room_close(1));
      await guest.waitForFunction(() => window.lost);
      await guest.evaluate(() => { window.lost = false; window.seat = window.farm = null; });
      await guest.keyboard.press('Enter');
      await guest.waitForFunction(() => window.seat === 2 && window.farm === 2 && window.backup);
      console.log('Guest reclaimed the same nation and farm');
    }
    await guest.keyboard.press('Escape');
    await frame();
    await guest.mouse.click(620,537); // Resign
    await frame();
    assert.equal(await guest.evaluate(() => window.resigned), false);
    await guest.mouse.click(620,364); // Confirm
    await guest.waitForFunction(() => window.resigned);
    const steps = await guest.evaluate(() => Number(document.querySelector('canvas').dataset.steps));
    await guest.waitForFunction(n => Number(document.querySelector('canvas').dataset.steps) > n, steps);
    console.log('Host relayed guest chat and kept the resigned guest spectating');
    if (!live) {
      await host.close();
      await guest.waitForFunction(() => window.lost);
      await guest.mouse.click(550,282);
      await guest.waitForFunction(() => importObject.env.room_status() === 1);
      const newcomer = await player(invite);
      await newcomer.keyboard.press('Enter');
      await newcomer.waitForFunction(() => window.seat === 1 && window.farm === 2);
      console.log('Elected guest recovered the snapshot and original room code');
    }
  }
  assert.deepEqual(errors, []);
  console.log('Host accepted guest farm and returned the updated realm');
} finally {await browser.close();}
