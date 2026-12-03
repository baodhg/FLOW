import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, rmSync, realpathSync as fsRealpath } from 'node:fs';

const realpathSync = fsRealpath.native;
import { spawnSync } from 'node:child_process';
import os from 'node:os';
import path from 'node:path';
import { projectScope, scopeSessions } from '../lib/session-scope.mjs';

const git = (cwd, ...args) => assert.equal(spawnSync('git', args, { cwd, encoding: 'utf8' }).status, 0);

test('keeps sessions from the repository and all of its worktrees', () => {
  const root = realpathSync(mkdtempSync(path.join(os.tmpdir(), 'flow-scope-')));
  try {
    const repo = path.join(root, 'netverse3d'), tree = path.join(root, 'elsewhere', 'feature'), other = path.join(root, 'other');
    mkdirSync(path.join(repo, 'src'), { recursive: true }); mkdirSync(other);
    git(repo, 'init', '-q'); git(repo, '-c', 'user.name=t', '-c', 'user.email=t@example.invalid', 'commit', '-q', '--allow-empty', '-m', 'init');
    git(repo, 'worktree', 'add', '-q', tree);
    const scope = projectScope(path.join(tree));
    assert.equal(scope.name, 'netverse3d');
    assert.equal(scope.root, repo);
    const s = (id, cwd) => ({ agent: 'codex', id, cwd });
    const kept = scopeSessions([s('main', repo), s('sub', path.join(repo, 'src')), s('tree', tree), s('other', other), s('win', 'C:\\Users\\Admin\\Desktop\\netverse3d'), s('gone', path.join(root, 'old', 'netverse3d')), s('inner', path.join(root, 'old', 'netverse3d', 'src')), s('none', '')], scope);
    assert.deepEqual(kept.map(x => x.id), ['main', 'sub', 'tree', 'win', 'gone']);
    const win = kept.find(x => x.id === 'win');
    assert.equal(win.mappedFrom, 'C:\\Users\\Admin\\Desktop\\netverse3d');
    assert.equal(win.launchCwd, repo);
    assert.equal(kept.find(x => x.id === 'main').mappedFrom, undefined);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test('outside git keeps the current directory and its children', () => {
  const root = realpathSync(mkdtempSync(path.join(os.tmpdir(), 'flow-scope-plain-')));
  try {
    const here = path.join(root, 'here');
    mkdirSync(path.join(here, 'child'), { recursive: true });
    const scope = projectScope(here);
    assert.equal(scope.root, here);
    const kept = scopeSessions([{ id: 'a', cwd: here }, { id: 'b', cwd: path.join(here, 'child') }, { id: 'c', cwd: root }], scope);
    assert.deepEqual(kept.map(x => x.id), ['a', 'b']);
  } finally { rmSync(root, { recursive: true, force: true }); }
});
