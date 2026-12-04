#!/usr/bin/env node
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const THREE_VERSION = '0.170.0';
const DEFAULT_THREE = `https://cdn.jsdelivr.net/npm/three@${THREE_VERSION}/`;
const VIEWS = ['iso', 'front', 'back', 'side', 'top'];
const LIGHTING = ['studio', 'night'];
const SETTLE_MS = 20000;

export function findChrome({ env = process.env, platform = process.platform, exists = fs.existsSync } = {}) {
  if (env.CHROME_PATH) return env.CHROME_PATH;
  const candidates = [];
  if (platform === 'darwin') candidates.push('/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', '/Applications/Chromium.app/Contents/MacOS/Chromium');
  else if (platform === 'win32') {
    for (const root of [env.ProgramFiles, env['ProgramFiles(x86)'], env.LOCALAPPDATA].filter(Boolean)) candidates.push(path.join(root, 'Google', 'Chrome', 'Application', 'chrome.exe'));
  } else {
    for (const dir of (env.PATH ?? '').split(path.delimiter).filter(Boolean)) {
      for (const name of ['google-chrome', 'google-chrome-stable', 'chromium', 'chromium-browser']) candidates.push(path.join(dir, name));
    }
  }
  return candidates.find((file) => exists(file)) ?? null;
}

export function chromeArgs(url, { screenshot, size = [900, 765], profile } = {}) {
  return [
    '--headless=new',
    '--hide-scrollbars',
    '--no-first-run',
    '--no-default-browser-check',
    '--enable-unsafe-swiftshader',
    '--use-angle=swiftshader',
    ...(profile ? [`--user-data-dir=${profile}`] : []),
    `--window-size=${size[0]},${size[1]}`,
    `--virtual-time-budget=${SETTLE_MS}`,
    screenshot ? `--screenshot=${screenshot}` : '--dump-dom',
    url,
  ];
}

function parseArgs(argv) {
  const options = { view: 'iso', lighting: 'studio', size: [900, 765], three: DEFAULT_THREE };
  const value = (i, flag) => {
    const next = argv[i + 1];
    if (!next || next.startsWith('--')) throw new Error(`${flag} needs a value`);
    return next;
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--out') options.out = path.resolve(value(i++, arg));
    else if (arg === '--view') options.view = value(i++, arg);
    else if (arg === '--lighting') options.lighting = value(i++, arg);
    else if (arg === '--three') options.three = value(i++, arg).replace(/\/?$/, '/');
    else if (arg === '--size') {
      const match = value(i++, arg).match(/^(\d+)x(\d+)$/);
      if (!match) throw new Error('--size needs WIDTHxHEIGHT, for example 900x765');
      options.size = [Number(match[1]), Number(match[2])];
    } else if (arg.startsWith('--')) throw new Error(`unknown option ${arg}`);
    else if (options.model) throw new Error('give one model');
    else options.model = path.resolve(arg);
  }
  if (!options.model) throw new Error('give the .glb to view');
  if (!VIEWS.includes(options.view)) throw new Error(`--view must be one of ${VIEWS.join(', ')}`);
  if (!LIGHTING.includes(options.lighting)) throw new Error(`--lighting must be one of ${LIGHTING.join(', ')}`);
  return options;
}

function serve(model, page) {
  const server = http.createServer((request, response) => {
    const route = new URL(request.url, 'http://local').pathname;
    if (route === '/view.html') {
      response.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
      response.end(page);
    } else if (route === '/model.glb') {
      response.writeHead(200, { 'content-type': 'model/gltf-binary' });
      fs.createReadStream(model).pipe(response);
    } else {
      response.writeHead(404);
      response.end();
    }
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve(server)));
}

function runChrome(chrome, args) {
  return new Promise((resolve) => {
    const child = spawn(chrome, args, { stdio: ['ignore', 'pipe', 'pipe'] });
    let out = '';
    child.stdout.on('data', (chunk) => { out += chunk; });
    child.on('close', (code) => resolve({ code, out }));
    child.on('error', (error) => resolve({ code: -1, out: '', error }));
  });
}

function readReport(dom) {
  const match = dom.match(/<pre id="report">([\s\S]*?)<\/pre>/);
  if (!match) return null;
  return JSON.parse(match[1].replace(/&quot;/g, '"').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&'));
}

async function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`${error.message}\nusage: view_glb.mjs <model.glb> [--out shot.png] [--view ${VIEWS.join('|')}] [--lighting ${LIGHTING.join('|')}] [--size 900x765] [--three <url>]\n`);
    process.exit(2);
  }
  if (!fs.existsSync(options.model)) {
    process.stderr.write(`${options.model} does not exist\n`);
    process.exit(2);
  }
  const page = fs.readFileSync(path.join(HERE, 'viewer', 'view.html'), 'utf8')
    .replaceAll('__THREE__', options.three)
    .replace('__SETTINGS__', JSON.stringify({ view: options.view, lighting: options.lighting, size: options.size }));
  const server = await serve(options.model, page);
  const url = `http://127.0.0.1:${server.address().port}/view.html`;
  if (!options.out) {
    process.stdout.write(`open ${url} — Ctrl-C to stop\n`);
    return;
  }
  const chrome = findChrome();
  if (!chrome) {
    server.close();
    process.stderr.write('Chrome was not found; set CHROME_PATH, or run without --out and open the printed address\n');
    process.exit(127);
  }
  const profile = fs.mkdtempSync(path.join(path.dirname(options.out), '.view-profile-'));
  try {
    const dom = await runChrome(chrome, chromeArgs(url, { size: options.size, profile }));
    const report = readReport(dom.out);
    if (!report) throw new Error(`could not load the viewer; three.js comes from ${options.three}`);
    if (report.error) throw new Error(`could not load ${path.basename(options.model)}: ${report.error}`);
    const shot = await runChrome(chrome, chromeArgs(url, { size: options.size, profile, screenshot: options.out }));
    if (shot.code !== 0 || !fs.existsSync(options.out)) throw new Error('Chrome did not write the screenshot');
    process.stdout.write(`${JSON.stringify({ ...report, screenshot: options.out }, null, 2)}\n`);
  } catch (error) {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  } finally {
    server.close();
    fs.rmSync(profile, { recursive: true, force: true });
  }
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) main();
