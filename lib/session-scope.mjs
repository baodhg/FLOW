import { existsSync } from 'node:fs';
import path from 'node:path';
import { git, realDir } from './util.mjs';

// The project a session list is about: the repository holding `cwd` with every
// worktree it has, or just `cwd` and its children outside git.
export function projectScope(cwd) {
  const here = realDir(cwd);
  const listed = git(here, ['worktree', 'list', '--porcelain']);
  const paths = listed.ok
    ? listed.out.split('\n').filter(line => line.startsWith('worktree ')).map(line => realDir(line.slice(9).trim()))
    : [];
  const root = paths[0] || here;
  return { root, name: path.basename(root), paths: paths.length ? paths : [here] };
}

const segments = value => String(value).split(/[\\/]+/).filter(Boolean);
const inside = (dir, base) => dir === base || dir.startsWith(base.endsWith(path.sep) ? base : base + path.sep);

// Sessions whose folder no longer exists here (another machine, a removed
// worktree) are kept when a folder in their path has the project's name, and
// resume from the project root; `mappedFrom` keeps the original path visible.
export function scopeSessions(sessions, scope) {
  const kept = [];
  const name = scope.name.toLocaleLowerCase();
  for (const session of sessions) {
    if (!session.cwd) continue;
    if (existsSync(session.cwd)) {
      const dir = realDir(session.cwd);
      if (scope.paths.some(base => inside(dir, base))) kept.push(session);
    } else if (segments(session.cwd).some(part => part.toLocaleLowerCase() === name)) {
      kept.push({ ...session, mappedFrom: session.cwd, launchCwd: scope.root });
    }
  }
  return kept;
}
