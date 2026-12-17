import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';

const read = path => readFileSync(new URL(path, import.meta.url), 'utf8');
const cargoVersion = path => read(path).match(/^version\s*=\s*"([^"\n]+)"/m)?.[1];
const version = cargoVersion('desktop/Cargo.toml');
assert.ok(version, 'Missing desktop/Cargo.toml package version');
assert.equal(cargoVersion('Cargo.toml'), version, 'Cargo.toml version');
assert.equal(JSON.parse(read('package.json')).version, version, 'package.json version');
const guide = read('desktop/README.md');
assert.equal(guide.split(/\r?\n/)[0], `# Offensive Front 3D ${version}`, 'desktop/README.md heading');
assert.equal(guide.match(/Use version (\S+) on desktop/)?.[1], version, 'Cross-play instructions');
// The same Rust menu is compiled for native and browser builds.
assert.match(read('desktop/src/ui.rs'), /Version "\s*,\s*env!\("CARGO_PKG_VERSION"\)/,
  'The in-game version must come from Cargo');
if (process.argv[2]) assert.equal(process.argv[2], `v${version}`, 'Release tag');
console.log(`Offensive Front ${version}`);
