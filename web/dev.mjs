// Development only: incremental Rust builds, Tailwind watch, and browser reload.
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { fileURLToPath } from 'node:url';
import { setTimeout as delay } from 'node:timers/promises';
import browserSync from 'browser-sync';
import chokidar from 'chokidar';

const root = fileURLToPath(new URL('..', import.meta.url));
process.chdir(root);
const browser = browserSync.create();
const children = new Set();
const watchers = [];
let app;
let ready = false;
let stopping = false;
let building = false;
let pending = false;
let debounce;

function start(command, args, options = {}) {
  const child = spawn(command, args, { cwd: root, stdio: 'inherit', ...options });
  children.add(child);
  child.once('exit', () => children.delete(child));
  child.on('error', error => {
    console.error(`[dev] ${command}: ${error.message}`);
    shutdown(1);
  });
  return child;
}

async function stop(child) {
  if (!child?.pid || child.exitCode !== null || child.signalCode !== null) return;
  const exited = once(child, 'exit');
  child.kill('SIGTERM');
  const timeout = setTimeout(() => child.kill('SIGKILL'), 3000);
  await exited;
  clearTimeout(timeout);
}

async function healthy() {
  try {
    return (await fetch('http://127.0.0.1:8000/api/health', {
      signal: AbortSignal.timeout(1500),
    })).ok;
  } catch {
    return false;
  }
}

async function rebuild() {
  if (building || stopping) return;
  building = true;
  try {
    while (pending && !stopping) {
      pending = false;
      console.log('[dev] Building Rust…');
      const [code] = await once(start('cargo', ['build', '--locked', '--bin', 'app']), 'exit');
      if (stopping) break;
      if (code !== 0) {
        console.error('[dev] Build failed. Fix the error and save; the last working app stays running.');
        continue;
      }
      // Skip an obsolete build if more edits arrived while Cargo was busy.
      if (pending) continue;
      ready = false;
      await stop(app);
      app = start(`${process.env.CARGO_TARGET_DIR || `${root}/target`}/debug/app`, []);
      const current = app;
      current.once('exit', () => { if (app === current) ready = false; });
      for (let attempt = 0; attempt < 120 && !stopping; attempt++) {
        if (current.exitCode !== null || current.signalCode !== null) break;
        if (await healthy()) {
          ready = true;
          console.log('[dev] App ready — reloading browsers.');
          browser.reload();
          break;
        }
        await delay(250);
      }
      if (!ready && !stopping) console.error('[dev] App did not become healthy. Check the startup error above.');
    }
  } finally {
    building = false;
  }
}

function queueBuild() {
  pending = true;
  clearTimeout(debounce);
  debounce = setTimeout(() => rebuild().catch(fatal), 300);
}

async function shutdown(code = 0) {
  if (stopping) return;
  stopping = true;
  clearTimeout(debounce);
  await Promise.all(watchers.map(watcher => watcher.close()));
  await Promise.all([...children].map(stop));
  browser.exit();
  process.exit(code);
}

function fatal(error) {
  console.error(error);
  shutdown(1);
}

process.once('SIGTERM', () => shutdown());
process.once('SIGINT', () => shutdown());

await new Promise((resolve, reject) => browser.init({
  proxy: 'http://127.0.0.1:8000',
  listen: '0.0.0.0',
  port: 3000,
  open: false,
  ui: false,
  online: false,
  notify: false,
  ghostMode: false,
  middleware: [(req, res, next) => {
    res.setHeader('Cache-Control', 'no-store');
    if (ready) return next();
    // Keeps a newly opened tab retrying during the first build or an app restart.
    res.writeHead(503, { 'Content-Type': 'text/html; charset=utf-8', 'Retry-After': '2' });
    res.end('<!doctype html><meta http-equiv="refresh" content="2"><title>Rustapp development</title><p>Rustapp sedang dibina. Halaman ini akan dimuat semula secara automatik.</p>');
  }],
}, error => error ? reject(error) : resolve()));

const [assetsCode] = await once(start(process.execPath, ['web/build.mjs']), 'exit');
if (assetsCode !== 0) throw new Error('Initial asset build failed');
const css = start(process.execPath, [
  'node_modules/tailwindcss/lib/cli.js', '-i', 'css/app.css', '-o', 'public/style.css',
  '--content', './views/**/*.html,./js/**/*.js', '--watch=always', '--poll',
], { cwd: `${root}/web` });
css.once('exit', () => { if (!stopping) fatal(new Error('Tailwind watcher stopped')); });

const watchOptions = { ignoreInitial: true, usePolling: true, interval: 300 };
watchers.push(chokidar.watch([
  'src/**/*.rs', 'migrations/*.sql', 'Cargo.toml', 'Cargo.lock', 'web/views/**/*.html',
], watchOptions).on('all', queueBuild).on('error', fatal));
watchers.push(chokidar.watch(['web/js/**/*.js', 'web/public/**/*'], {
  ...watchOptions, awaitWriteFinish: { stabilityThreshold: 300, pollInterval: 100 },
}).on('all', () => { if (ready) browser.reload(); }).on('error', fatal));
queueBuild();
