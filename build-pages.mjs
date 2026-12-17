import { execFileSync } from 'node:child_process';
import { mkdir, copyFile, readFile, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';

const target = 'wasm32-unknown-unknown';
const args = ['--locked', '--manifest-path', 'desktop/Cargo.toml'];
execFileSync('cargo', ['build', ...args, '--release', '--target', target], { stdio: 'inherit' });
// Use the runtime bundled with the locked engine, never a floating CDN version.
const meta = JSON.parse(execFileSync('cargo', ['metadata', ...args, '--format-version', '1', '--filter-platform', target]));
const engine = dirname(meta.packages.find(p => p.name === 'miniquad').manifest_path);
await mkdir('pages-dist', {recursive: true});
await copyFile(join(meta.target_directory, target, 'release/offensive-front-3d.wasm'), 'pages-dist/game.wasm');
await copyFile(join(engine, 'js/gl.js'), 'pages-dist/engine.js');
await copyFile('node_modules/peerjs/dist/peerjs.min.js', 'pages-dist/peerjs.min.js');
for (const file of ['index.html', 'game.js', 'rooms.js']) await copyFile('web/' + file, 'pages-dist/' + file);
const peerLicenses = ['peerjs', 'peerjs-js-binarypack', 'eventemitter3', '@msgpack/msgpack', 'sdp', 'webrtc-adapter'].map(name => `node_modules/${name}/LICENSE${name === 'webrtc-adapter' ? '.md' : ''}`);
const notices = await Promise.all(['desktop/FONT-LICENSE', 'desktop/assets/CREDITS.txt', join(engine, 'LICENSE-MIT'), ...peerLicenses].map(path => readFile(path, 'utf8')));
await writeFile('pages-dist/THIRD-PARTY-NOTICES.txt', notices.join('\n\n'));
