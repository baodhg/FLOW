import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { chromeArgs, findChrome } from '../skills/blender-craft/scripts/view_glb.mjs';
import { box, glb } from './fixtures/glb.mjs';

const VIEW = path.resolve(import.meta.dirname, '..', 'skills', 'blender-craft', 'scripts', 'view_glb.mjs');
const chrome = findChrome();
const hasChrome = chrome !== null;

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

test('a model is drawn by three.js and the engine-side numbers are reported', { skip: !hasChrome && 'Chrome is not installed', timeout: 120000 }, (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'view-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const model = path.join(dir, 'crate.glb');
  fs.writeFileSync(model, glb([{ name: 'crate', ...box([0, 0, 0.5], [1, 1, 1]) }]));
  const shot = path.join(dir, 'crate.png');
  const run = spawnSync(process.execPath, [VIEW, model, '--out', shot, '--size', '320x240', '--lighting', 'night'], { encoding: 'utf8', timeout: 100000 });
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

test('a file that does not load is reported instead of an empty picture', { skip: !hasChrome && 'Chrome is not installed', timeout: 120000 }, (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'view-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const model = path.join(dir, 'broken.glb');
  fs.writeFileSync(model, 'not a model');
  const run = spawnSync(process.execPath, [VIEW, model, '--out', path.join(dir, 'x.png')], { encoding: 'utf8', timeout: 100000 });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /could not load/);
});
