#!/usr/bin/env node
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const THREE_VERSION = '0.170.0';
const DEFAULT_THREE = `https://cdn.jsdelivr.net/npm/three@${THREE_VERSION}/`;
const VIEWS = ['iso', 'front', 'back', 'side', 'top'];
const LIGHTING = ['studio', 'night'];
const SETTLE_MS = 20000;
const BROWSER_LIMIT_MS = Number(process.env.VIEW_GLB_TIMEOUT_MS) || SETTLE_MS + 100000;
const TYPES = { '.js': 'text/javascript', '.mjs': 'text/javascript', '.json': 'application/json', '.wasm': 'application/wasm' };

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
    else if (arg === '--three') options.three = value(i++, arg);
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
  Object.assign(options, threeSource(options.three));
  return options;
}

function threeSource(value) {
  if (fs.existsSync(path.join(value, 'build', 'three.module.js'))) return { threeDir: path.resolve(value), threeBase: '/three/' };
  let url;
  try {
    url = new URL(value);
  } catch {
    url = null;
  }
  if (!url || !['http:', 'https:'].includes(url.protocol) || /["<>\s]/.test(value)) {
    throw new Error('--three needs an http(s) address of a three.js package, or a folder holding build/three.module.js');
  }
  return { threeBase: url.href.replace(/\/?$/, '/') };
}

function serve(model, page, threeDir) {
  const server = http.createServer((request, response) => {
    const { port } = server.address();
    if (request.headers.host !== `127.0.0.1:${port}`) {
      response.writeHead(403);
      response.end();
      return;
    }
    const route = new URL(request.url, 'http://local').pathname;
    if (route === '/view.html') {
      response.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
      response.end(page);
    } else if (route === '/model.glb') {
      response.writeHead(200, { 'content-type': 'model/gltf-binary' });
      fs.createReadStream(model).pipe(response);
    } else if (threeDir && route.startsWith('/three/')) {
      let file;
      try {
        file = path.resolve(threeDir, `.${decodeURIComponent(route.slice('/three'.length))}`);
      } catch {
        response.writeHead(400);
        response.end();
        return;
      }
      if (!file.startsWith(threeDir + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
        response.writeHead(404);
        response.end();
        return;
      }
      response.writeHead(200, { 'content-type': TYPES[path.extname(file)] ?? 'application/octet-stream' });
      fs.createReadStream(file).pipe(response);
    } else {
      response.writeHead(404);
      response.end();
    }
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve(server)));
}

function runChrome(chrome, args) {
  return new Promise((resolve) => {
    const child = spawn(chrome, args, { stdio: ['ignore', 'pipe', 'ignore'] });
    let out = '';
    let settled = false;
    const settle = (result) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      resolve(result);
    };
    const timer = setTimeout(() => {
      child.once('exit', () => settle({ code: -1, out, timedOut: true }));
      child.kill('SIGKILL');
      setTimeout(() => settle({ code: -1, out, timedOut: true }), 3000).unref();
    }, BROWSER_LIMIT_MS);
    child.stdout.on('data', (chunk) => { out += chunk; });
    child.on('close', (code) => settle({ code, out }));
    child.on('error', (error) => settle({ code: -1, out: '', error }));
  });
}

function readReport(dom) {
  const match = dom.match(/<pre id="report">([\s\S]*?)<\/pre>/);
  if (!match || !match[1].trim()) return null;
  try {
    return JSON.parse(match[1].replace(/&quot;/g, '"').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&'));
  } catch {
    return null;
  }
}

async function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`${error.message}\nusage: view_glb.mjs <model.glb> [--out shot.png] [--view ${VIEWS.join('|')}] [--lighting ${LIGHTING.join('|')}] [--size 900x765] [--three <url|folder>]\n`);
    process.exit(2);
  }
  if (!fs.existsSync(options.model)) {
    process.stderr.write(`${options.model} does not exist\n`);
    process.exit(2);
  }
  const imports = { imports: { three: `${options.threeBase}build/three.module.js`, 'three/addons/': `${options.threeBase}examples/jsm/` } };
  const settings = { view: options.view, lighting: options.lighting, size: options.size };
  const page = fs.readFileSync(path.join(HERE, 'viewer', 'view.html'), 'utf8')
    .replace('__IMPORTS__', () => JSON.stringify(imports))
    .replace('__SETTINGS__', () => JSON.stringify(settings));
  const server = await serve(options.model, page, options.threeDir);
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
  let profile;
  try {
    profile = fs.mkdtempSync(path.join(os.tmpdir(), 'view-glb-'));
    const dom = await runChrome(chrome, chromeArgs(url, { size: options.size, profile }));
    if (dom.timedOut) throw new Error(`Chrome did not finish within ${BROWSER_LIMIT_MS / 1000} s`);
    const report = readReport(dom.out);
    if (!report) throw new Error(`could not load the viewer; three.js comes from ${options.threeDir ?? options.threeBase}`);
    if (report.error) throw new Error(`could not load ${path.basename(options.model)}: ${report.error}`);
    const shot = await runChrome(chrome, chromeArgs(url, { size: options.size, profile, screenshot: options.out }));
    if (shot.timedOut) throw new Error(`Chrome did not finish within ${BROWSER_LIMIT_MS / 1000} s`);
    if (shot.code !== 0 || !fs.existsSync(options.out)) throw new Error('Chrome did not write the screenshot');
    process.stdout.write(`${JSON.stringify({ ...report, screenshot: options.out }, null, 2)}\n`);
  } catch (error) {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  } finally {
    server.close();
    if (profile) {
      try {
        fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
      } catch (error) {
        process.stderr.write(`could not remove the browser profile ${profile}: ${error.message}\n`);
      }
    }
  }
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) main();
