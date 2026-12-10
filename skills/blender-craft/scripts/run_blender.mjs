#!/usr/bin/env node
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const PYTHON_ERROR_EXIT = '3';
const NOT_FOUND_EXIT = 127;
const NO_BYTECODE = 'import sys; sys.dont_write_bytecode = True';

function defaultRoots(platform) {
  if (platform === 'darwin') return ['/Applications', path.join(os.homedir(), 'Applications')];
  if (platform === 'win32') return [path.join(process.env.ProgramFiles || 'C:\\Program Files', 'Blender Foundation')];
  return [];
}

function versionOf(name) {
  return (name.match(/\d+/g) || ['0']).map(Number);
}

function newer(a, b) {
  const va = versionOf(a);
  const vb = versionOf(b);
  for (let i = 0; i < Math.max(va.length, vb.length); i += 1) {
    const diff = (vb[i] ?? 0) - (va[i] ?? 0);
    if (diff) return diff;
  }
  return 0;
}

function installed(root, platform) {
  let entries;
  try {
    entries = fs.readdirSync(root);
  } catch {
    return [];
  }
  const relative = platform === 'darwin' ? ['Contents', 'MacOS', 'Blender'] : ['blender.exe'];
  return entries
    .filter((name) => /^blender/i.test(name))
    .sort(newer)
    .map((name) => path.join(root, name, ...relative))
    .filter((file) => fs.existsSync(file));
}

export function findBlender({ env = process.env, platform = process.platform, roots = defaultRoots(platform) } = {}) {
  if (env.BLENDER_PATH) return env.BLENDER_PATH;
  for (const root of roots) {
    const [best] = installed(root, platform);
    if (best) return best;
  }
  return 'blender';
}

export function blenderArgs(script, args = [], { open } = {}) {
  return ['-b', ...(open ? [open] : []), '--factory-startup', '--python-exit-code', PYTHON_ERROR_EXIT, '--python-expr', NO_BYTECODE, '-P', script, '--', ...args];
}

export function runBlender(script, args = [], { open, env = {}, stdio = 'inherit' } = {}) {
  const blender = findBlender();
  const run = spawnSync(blender, blenderArgs(script, args, { open }), { stdio, env: { ...process.env, ...env } });
  if (run.error) {
    process.stderr.write(`Could not start Blender at "${blender}". Install Blender or set BLENDER_PATH to its executable.\n`);
    return NOT_FOUND_EXIT;
  }
  return run.status ?? 1;
}

function main(argv) {
  const split = argv.indexOf('--');
  const head = split < 0 ? argv : argv.slice(0, split);
  const rest = split < 0 ? [] : argv.slice(split + 1);
  const openAt = head.indexOf('--open');
  const open = openAt < 0 ? undefined : head[openAt + 1];
  const script = openAt < 0 ? head[0] : head.filter((_, i) => i !== openAt && i !== openAt + 1)[0];
  if (!script) {
    process.stderr.write('usage: run_blender.mjs <script.py> [--open file.blend] [-- script args...]\n');
    return 2;
  }
  return runBlender(path.resolve(script), rest, { open: open && path.resolve(open) });
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) process.exitCode = main(process.argv.slice(2));
