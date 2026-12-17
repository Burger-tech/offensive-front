import { readFile } from 'node:fs/promises';
import { chromium } from 'playwright';
import assert from 'node:assert/strict';

// Relay only signaling locally. Both browsers use real WebRTC and the packaged WASM.
const live = process.env.FRONT_LIVE_ROOMS === '1';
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
    const read = importObject.env.room_read;
    importObject.env.room_read = (...args) => {
      read(...args);
      if (args[0] !== 1) return;
      const state = JSON.parse(new TextDecoder().decode(new Uint8Array(wasm_memory.buffer,args[1],args[2])));
      window.farm = state.realms[2].build[0];
    };
    ${await readFile("pages-dist/game.js", "utf8")} `}));
  await page.goto(invite || 'https://game.test/');
  await page.waitForSelector('canvas[data-phase="welcome"]',{timeout:60000});
  if (!invite) await page.mouse.click(300,520);
  await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
  return page;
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
  const guest = await player(invite);
  if (!live) assert.equal(clients.size,1);
  await guest.keyboard.press('Enter');
  await guest.waitForFunction(() => window.farm === 1, null, {timeout:60000});
  await host.mouse.click(550,580);
  await host.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
  await host.keyboard.press('Space');
  await guest.waitForFunction(() => Number(document.querySelector('canvas').dataset.steps) > 5);
  console.log('Guest clock advanced with host');
  await guest.mouse.click(488,688);
  await guest.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
  await guest.mouse.click(776,281);
  await guest.waitForFunction(() => window.farm === 2);
  assert.deepEqual(errors, []);
  console.log('Host accepted guest farm and returned the updated realm');
} finally {await browser.close();}
