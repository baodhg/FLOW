import fs from 'node:fs';
import path from 'node:path';
import { isFlowHookCommand } from './hook-command.mjs';

const SKILL_DIRS = ['.claude/skills', '.agents/skills'];
const BRIDGE_MARK = '## agent-flow — quy trình toàn cục';

function readOr(file, fallback = '') {
  try {
    return fs.readFileSync(file, 'utf8');
  } catch {
    return fallback;
  }
}

function flowHooksIn(file) {
  try {
    const json = JSON.parse(readOr(file, '{}') || '{}');
    return Object.values(json.hooks || {})
      .flat()
      .flatMap((group) => group?.hooks || [])
      .map((hook) => hook?.command)
      .filter(isFlowHookCommand);
  } catch {
    return [];
  }
}

function hookEntry(command) {
  const plain = /^node "([^"]+)" hook /.exec(command);
  if (plain) return plain[1];
  const encoded = / ([\w-]+)$/.exec(command);
  return encoded ? Buffer.from(encoded[1], 'base64url').toString('utf8') : '';
}

function samePath(a, b) {
  const norm = (p) => {
    try {
      return fs.realpathSync(p).toLowerCase();
    } catch {
      return path.resolve(p).toLowerCase();
    }
  };
  return norm(a) === norm(b);
}

function older(stamped, running) {
  const parts = (v) => String(v).split(/[.-]/).slice(0, 2).map((n) => Number.parseInt(n, 10) || 0);
  const [a, b] = [parts(stamped), parts(running)];
  for (let i = 0; i < 2; i++) if (a[i] !== b[i]) return a[i] < b[i];
  return false;
}

function packSkillNames(packageDir) {
  try {
    return new Set(fs.readdirSync(path.join(packageDir, 'skills')));
  } catch {
    return new Set();
  }
}

export function installHealth({ repoDir, home, packageDir, version, stamp }) {
  const found = [];
  if (!stamp?.version) found.push(`.flow chưa ghi phiên bản FLOW đã tạo nó — chạy \`flow onboard refresh\``);
  else if (older(stamp.version, version)) found.push(`.flow được ghi bởi FLOW ${stamp.version}, đang chạy ${version} — chạy \`flow onboard refresh\` rồi soát lại`);

  const running = path.join(packageDir, 'bin', 'flow.mjs');
  const userHooks = flowHooksIn(path.join(home, '.claude', 'settings.json'));
  const repoHooks = flowHooksIn(path.join(repoDir, '.claude', 'settings.local.json'));
  if (userHooks.length && repoHooks.length) found.push('hook FLOW có cả ở cấp người dùng và trong `.claude/settings.local.json` của repo nên chạy hai lần — chạy `flow install --scope project` để gỡ bản của repo');
  for (const [where, commands] of [['cấp người dùng', userHooks], ['repo', repoHooks]]) {
    for (const entry of new Set(commands.map(hookEntry).filter(Boolean))) {
      if (samePath(entry, running)) continue;
      const state = fs.existsSync(entry) ? 'một bản cài FLOW khác' : 'đường dẫn không tồn tại';
      found.push(`hook ${where} trỏ tới ${entry} (${state}), không phải bản đang chạy ${running} — chạy lại \`flow install --hooks\``);
    }
  }

  const names = packSkillNames(packageDir);
  for (const dir of SKILL_DIRS) {
    let entries = [];
    try {
      entries = fs.readdirSync(path.join(repoDir, dir));
    } catch {
      continue;
    }
    const copies = entries.filter((name) => name === 'flow' || name.startsWith('flow-') || names.has(name));
    if (!copies.length) continue;
    const userHas = fs.existsSync(path.join(home, dir, 'flow', 'SKILL.md'));
    found.push(`${dir} của repo giữ ${copies.length} skill của gói (${copies.slice(0, 4).join(', ')}${copies.length > 4 ? ', …' : ''}) — ${userHas ? 'cấp người dùng đã có, gỡ bản của repo bằng `flow install --scope project --adopt`' : 'bản chép không theo phiên bản gói, chạy `flow install --scope project --adopt`'}`);
  }

  const local = readOr(path.join(repoDir, 'CLAUDE.local.md'));
  if (local.includes(BRIDGE_MARK)) {
    const named = /nằm ở `([^`]+)`/.exec(local)?.[1];
    if (named && !fs.existsSync(named)) found.push(`CLAUDE.local.md trỏ tới ${named}, thư mục không tồn tại — chạy \`flow install --scope project\``);
    if (readOr(path.join(home, '.claude', 'CLAUDE.md')).includes(BRIDGE_MARK)) found.push('khối chỉ dẫn FLOW có cả trong `~/.claude/CLAUDE.md` và `CLAUDE.local.md` nên được nạp hai lần — chạy `flow install --scope project`');
  }
  return found;
}
