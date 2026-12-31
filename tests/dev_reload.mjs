// Run with Node 22+ on the host while compose.dev.yaml is active.
// Temporarily edits fixtures and restores them; do not edit these files concurrently.
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { setTimeout as delay } from 'node:timers/promises';

const root = fileURLToPath(new URL('..', import.meta.url));
process.chdir(root);
const base = 'http://127.0.0.1:8080';
const marker = `rustapp_reload_${Date.now()}`;
const edited = new Map();
let reloads = 0;
let connected = false;

async function until(check, label, timeout = 60000) {
  const end = Date.now() + timeout;
  while (Date.now() < end) {
    if (await check()) return;
    await delay(300);
  }
  throw new Error(`Timed out: ${label}`);
}

async function get(path) {
  const response = await fetch(base + path, {
    headers: { Accept: 'text/html,application/xhtml+xml,application/json;q=0.9,*/*;q=0.8' },
    signal: AbortSignal.timeout(3000),
  });
  assert.equal(response.status, 200, path);
  return response.text();
}

async function edit(path, transform) {
  const original = await readFile(path, 'utf8');
  const changed = transform(original);
  edited.set(path, { original, changed });
  await writeFile(path, changed);
}

async function restore(path) {
  const { original, changed } = edited.get(path);
  assert.equal(await readFile(path, 'utf8'), changed, `Concurrent edit: refusing to overwrite ${path}`);
  await writeFile(path, original);
  edited.delete(path);
}

assert.ok((await get('/items')).includes('browser-sync-client'), 'BrowserSync client must be injected into HTML');
const socket = new WebSocket(`${base.replace('http', 'ws')}/browser-sync/socket.io/?EIO=4&transport=websocket`);
socket.addEventListener('message', ({ data }) => {
  if (data.startsWith('0')) socket.send('40/browser-sync,');
  if (data === '2') socket.send('3');
  if (data.startsWith('40/browser-sync,')) connected = true;
  if (data.startsWith('42/browser-sync,')) {
    const [event] = JSON.parse(data.slice('42/browser-sync,'.length));
    if (event === 'browser:reload') reloads++;
  }
});

try {
  await until(() => connected, 'BrowserSync WebSocket connection');
  for (const [file, path, change] of [
    ['web/js/items.js', '/js/items.js', text => `${text}\n// ${marker}\n`],
    ['web/css/app.css', '/style.css', text => `${text}\n.${marker} { color: rgb(1, 2, 3); }\n`],
    ['web/views/items/index.html', '/items', text => text.replace('<title>', `<title>${marker} `)],
  ]) {
    const before = reloads;
    await edit(file, change);
    await until(async () => {
      try { return (await get(path)).includes(marker) && reloads > before; }
      catch { return false; }
    }, `${file} update and browser reload`);
    console.log(`PASS save ${file}: updated response + browser reload event`);
    await restore(file);
    await until(async () => {
      try { return !(await get(path)).includes(marker); }
      catch { return false; }
    }, `restore ${file}`);
  }

  await edit('src/main.rs', text => `${text}\ncompile_error!("${marker}");\n`);
  await until(() => {
    const logs = execFileSync('docker', ['compose', '-f', 'compose.dev.yaml', 'logs', '--no-color', '--tail=100', 'app'], { encoding: 'utf8' });
    return logs.includes(`error: ${marker}`) && logs.includes('[dev] Build failed.');
  }, 'failed compile observed in development logs');
  assert.match(await get('/items'), /Inventori/);
  console.log('PASS compile failure: previous app still responds');
  const before = reloads;
  await restore('src/main.rs');
  await until(() => reloads > before, 'reload after fixing Rust error');
  await get('/api/health');
  console.log('PASS corrected Rust: app recovered and browser reload event received');
} finally {
  socket.close();
  for (const file of [...edited.keys()]) await restore(file);
}
