import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import http from 'node:http';
import { test } from 'node:test';
import { chromeArgs, findChrome } from '../skills/blender-craft/scripts/view_glb.mjs';
import { box, glb } from './fixtures/glb.mjs';

const VIEW = path.resolve(import.meta.dirname, '..', 'skills', 'blender-craft', 'scripts', 'view_glb.mjs');
const chrome = findChrome();
const online = await fetch('https://cdn.jsdelivr.net/npm/three@0.170.0/package.json', { signal: AbortSignal.timeout(5000) }).then((r) => r.ok, () => false);
const canRender = chrome !== null && online;
const skipRender = chrome === null ? 'Chrome is not installed' : !online && 'three.js cannot be fetched (offline)';
const fakeChrome = (process.platform === 'win32' && 'a fake browser script cannot run on Windows') || (process.execPath.includes(' ') && 'node lives in a path with spaces, which a shebang cannot hold');

function fakeBrowser(t, body) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'fake-chrome-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const file = path.join(dir, 'chrome');
  fs.writeFileSync(file, `#!${process.execPath}\n${body}\n`, { mode: 0o755 });
  return { dir, file };
}

function startViewer(t, dir, args) {
  const child = spawn(process.execPath, [VIEW, ...args], { stdio: ['ignore', 'pipe', 'pipe'] });
  const exited = new Promise((resolve) => child.once('exit', resolve));
  t.after(async () => {
    child.kill();
    await Promise.race([exited, new Promise((resolve) => setTimeout(resolve, 5000).unref())]);
    fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  });
  return child;
}

function crateFile(dir) {
  const model = path.join(dir, 'crate.glb');
  fs.writeFileSync(model, glb([{ name: 'crate', ...box([0, 0, 0.5], [1, 1, 1]) }]));
  return model;
}

test('CHROME_PATH wins over every installed browser', () => {
  assert.equal(findChrome({ env: { CHROME_PATH: '/opt/chrome' }, platform: 'linux', exists: () => false }), '/opt/chrome');
});

test('the usual install folder is used on each platform', () => {
  const mac = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
  assert.equal(findChrome({ env: {}, platform: 'darwin', exists: (file) => file === mac }), mac);
  const win = path.join('C:\\Program Files', 'Google', 'Chrome', 'Application', 'chrome.exe');
  assert.equal(findChrome({ env: { ProgramFiles: 'C:\\Program Files' }, platform: 'win32', exists: (file) => file === win }), win);
  assert.equal(findChrome({ env: { PATH: '' }, platform: 'linux', exists: () => false }), null);
});

test('the browser runs headless with software WebGL and waits for the page to settle', () => {
  const args = chromeArgs('http://127.0.0.1:1/view.html', { screenshot: '/tmp/a.png', size: [640, 480] });
  assert.ok(args.includes('--headless=new'));
  assert.ok(args.includes('--screenshot=/tmp/a.png'));
  assert.ok(args.includes('--window-size=640,480'));
  assert.ok(args.some((arg) => arg.startsWith('--virtual-time-budget=')));
  assert.ok(args.includes('--enable-unsafe-swiftshader'));
  assert.equal(args.at(-1), 'http://127.0.0.1:1/view.html');
});

test('a model is drawn by three.js and the engine-side numbers are reported', { skip: !canRender && skipRender, timeout: 300000 }, (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'view-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const model = path.join(dir, 'crate.glb');
  fs.writeFileSync(model, glb([{ name: 'crate', ...box([0, 0, 0.5], [1, 1, 1]) }]));
  const shot = path.join(dir, 'crate.png');
  const run = spawnSync(process.execPath, [VIEW, model, '--out', shot, '--size', '320x240', '--lighting', 'night'], { encoding: 'utf8', timeout: 280000 });
  assert.equal(run.status, 0, run.stdout + run.stderr);
  const report = JSON.parse(run.stdout);
  assert.equal(report.three, '170');
  assert.equal(report.triangles, 12);
  assert.equal(report.drawCalls, 1);
  assert.equal(report.lighting, 'night');
  assert.equal(report.environment, 'room', 'metals need something to reflect or they render black');
  assert.deepEqual(report.missingNormals, ['crate']);
  assert.ok(fs.statSync(shot).size > 1000, 'a screenshot was written');
});

test('a file that does not load is reported instead of an empty picture', { skip: !canRender && skipRender, timeout: 300000 }, (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'view-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const model = path.join(dir, 'broken.glb');
  fs.writeFileSync(model, 'not a model');
  const run = spawnSync(process.execPath, [VIEW, model, '--out', path.join(dir, 'x.png')], { encoding: 'utf8', timeout: 280000 });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /could not load/);
});

test('a browser that prints a lot and then hangs is stopped instead of waited on forever', { skip: fakeChrome, timeout: 60000 }, (t) => {
  const { dir, file } = fakeBrowser(t, "process.stderr.write('x'.repeat(1 << 20)); setInterval(() => {}, 1000);");
  const before = fs.readdirSync(os.tmpdir()).filter((name) => name.startsWith('view-glb-'));
  const run = spawnSync(process.execPath, [VIEW, crateFile(dir), '--out', path.join(dir, 'x.png')], { encoding: 'utf8', timeout: 50000, env: { ...process.env, CHROME_PATH: file, VIEW_GLB_TIMEOUT_MS: '3000' } });
  assert.equal(run.status, 1, run.stderr);
  assert.match(run.stderr, /did not finish/);
  const profiles = fs.readdirSync(os.tmpdir()).filter((name) => name.startsWith('view-glb-') && !before.includes(name));
  assert.deepEqual(profiles, [], 'the browser profile is removed after a stopped run');
});

test('a viewer page that never reports is named as the failure, not a JSON error', { skip: fakeChrome, timeout: 60000 }, (t) => {
  const { dir, file } = fakeBrowser(t, `process.stdout.write('<html><body><pre id="report"></pre></body></html>');`);
  const run = spawnSync(process.execPath, [VIEW, crateFile(dir), '--out', path.join(dir, 'x.png')], { encoding: 'utf8', timeout: 50000, env: { ...process.env, CHROME_PATH: file } });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /could not load the viewer/);
  assert.doesNotMatch(run.stderr, /JSON/);
});

test('--three must be a web address or a folder holding three.js', (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'view-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  for (const bad of ['not a place', path.join(dir, 'missing'), 'https://x/"}<script>']) {
    const run = spawnSync(process.execPath, [VIEW, crateFile(dir), '--three', bad], { encoding: 'utf8', timeout: 20000 });
    assert.equal(run.status, 2, bad);
    assert.match(run.stderr, /--three/);
  }
});

test('the local server answers only requests addressed to itself', { timeout: 60000 }, async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'view-'));
  const child = startViewer(t, dir, [crateFile(dir)]);
  const url = await new Promise((resolve, reject) => {
    child.stdout.on('data', (chunk) => {
      const match = String(chunk).match(/open (http:\/\/\S+)/);
      if (match) resolve(match[1]);
    });
    child.on('exit', () => reject(new Error('the viewer stopped')));
  });
  const { port } = new URL(url);
  const ask = (host) => new Promise((resolve) => {
    http.get({ host: '127.0.0.1', port, path: '/model.glb', headers: { host } }, (response) => { response.resume(); resolve(response.statusCode); });
  });
  assert.equal(await ask(`127.0.0.1:${port}`), 200);
  assert.equal(await ask('attacker.example'), 403);
});

test('a malformed address is answered with an error and the viewer keeps running', { timeout: 60000 }, async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'view-'));
  const three = path.join(dir, 'three');
  fs.mkdirSync(path.join(three, 'build'), { recursive: true });
  fs.writeFileSync(path.join(three, 'build', 'three.module.js'), 'export const REVISION = "0";');
  const child = startViewer(t, dir, [crateFile(dir), '--three', three]);
  const url = await new Promise((resolve, reject) => {
    child.stdout.on('data', (chunk) => {
      const match = String(chunk).match(/open (http:\/\/\S+)/);
      if (match) resolve(match[1]);
    });
    child.on('exit', () => reject(new Error('the viewer stopped')));
  });
  const { port } = new URL(url);
  const ask = (route) => new Promise((resolve, reject) => {
    http.get({ host: '127.0.0.1', port, path: route }, (response) => { response.resume(); resolve(response.statusCode); }).on('error', reject);
  });
  assert.equal(await ask('/three/%E0'), 400);
  assert.equal(await ask('/three/build/three.module.js'), 200, 'the server is still up');
});
