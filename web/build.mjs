import { mkdir, copyFile } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

process.chdir(fileURLToPath(new URL('.', import.meta.url)));
await mkdir('public', { recursive: true });
execFileSync(process.execPath, [
  'node_modules/tailwindcss/lib/cli.js', '-i', 'css/app.css',
  '-o', 'public/style.css', '--content', './views/**/*.html,./js/**/*.js', '--minify',
], { stdio: 'inherit' });
await copyFile('node_modules/alpinejs/dist/cdn.min.js', 'public/alpine.js');
