import { chromium } from 'playwright';
import assert from 'node:assert/strict';
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH, args: ['--enable-unsafe-swiftshader', '--use-angle=swiftshader'] });
try {
  const page = await browser.newPage({ viewport: {width: 1280, height: 760} });
  const errors = [];
  page.on('pageerror', e => { console.error(e); errors.push(e.message); });
  page.on('console', msg => { if (msg.type() === 'error' || msg.type() === 'warning') console.log(msg.text().slice(0,500)); });
  await page.route('https://game.test/**', route => {
    const name = new URL(route.request().url()).pathname.split('/').pop() || 'index.html';
    return ['index.html','game.wasm','engine.js','game.js','rooms.js','peerjs.min.js'].includes(name) ? route.fulfill({path:`pages-dist/${name}`}) : route.abort();
  });
  await page.addInitScript(() => {
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      if (this.buffer?.numberOfChannels === 2 && this.buffer.getChannelData(0).some(x => x !== 0)) window.hasMix = true;
      return start.apply(this, args);
    };
  });
  await page.goto('https://game.test/offensive-front/');
  const phase = name => page.waitForSelector(`canvas[data-phase="${name}"]`, {timeout:45000});
  await phase('welcome');
  await page.mouse.click(300,435);
  await page.waitForSelector('canvas[data-eras="1"]');
  await page.mouse.click(180,478); // Start (guided on first run)
  await phase('eras');
  await page.keyboard.press('Space');
  await page.waitForFunction(() => Number(document.querySelector('canvas').dataset.steps) > 20);
  if (process.env.CAPTURE) await page.screenshot({path:process.env.CAPTURE});
  await page.keyboard.press('m');
  await page.waitForFunction(() => localStorage.getItem('front.settings')?.includes('music=off'));
  await page.waitForFunction(() => window.hasMix);
  await page.reload();
  await phase('welcome');
  await page.waitForSelector('canvas[data-eras="1"]');
  assert.deepEqual(errors, []);
  console.log('3D campaign, era toggle, simulation and audio settings passed');
} finally { await browser.close(); }
