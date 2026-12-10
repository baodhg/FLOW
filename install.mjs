#!/usr/bin/env node
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { renderBanner } from './lib/banner.mjs';
import { writeExcludeBlock } from './lib/excludes.mjs';
import { flowHookCommand, isFlowHookCommand } from './lib/hook-command.mjs';
import { pickLanguage } from './lib/lang.mjs';
import { escapeRegExp, git, gitPath, gitRoot } from './lib/util.mjs';
import { CORE_SKILLS, runsFromNpxCache } from './lib/wizard.mjs';

const HOME_DIR = path.dirname(fileURLToPath(import.meta.url));
const USER = os.homedir();
const argv = process.argv.slice(2);
const args = new Set(argv);
const UNINSTALL = args.has('--uninstall');
const NO_BRIDGE = args.has('--no-bridge');
const DRY = args.has('--dry');
const ADOPT = args.has('--adopt');
const HOOKS = args.has('--hooks');
const KNOWN_AGENTS = ['claude', 'codex', 'gemini'];

function listFlag(name) {
  const inline = argv.find((a) => a.startsWith(`--${name}=`));
  if (inline) return inline.slice(name.length + 3).split(',').filter(Boolean);
  const at = argv.indexOf(`--${name}`);
  if (at < 0) return null;
  const value = argv[at + 1];
  return value && !value.startsWith('--') ? value.split(',').filter(Boolean) : [];
}

function valueFlag(name) {
  const inline = argv.find((a) => a.startsWith(`--${name}=`));
  if (inline) return inline.slice(name.length + 3);
  const at = argv.indexOf(`--${name}`);
  return at >= 0 ? argv[at + 1] : undefined;
}

const CHOSEN_AGENTS = listFlag('agents');
const CHOSEN_SKILLS = listFlag('skills');
const SCOPE = valueFlag('scope') || 'user';
const PROJECT = SCOPE === 'project';
const PROJECT_ROOT = PROJECT ? gitRoot(path.resolve(valueFlag('dir') || process.cwd())) : null;
const BASE = PROJECT_ROOT || USER;
const PROJECT_EXCLUDE_BEGIN = '# >>> flow-harness project install';
const PROJECT_EXCLUDE_END = '# <<< flow-harness project install';
function readOrEmpty(file) {
  try {
    return fs.readFileSync(file, 'utf8');
  } catch {
    return '';
  }
}

function userHasFlowHooks() {
  try {
    const json = JSON.parse(readOrEmpty(path.join(USER, '.claude', 'settings.json')) || '{}');
    return Object.values(json.hooks || {}).flat().some((g) => (g.hooks || []).some((h) => isFlowHookCommand(h?.command)));
  } catch {
    return false;
  }
}

const USER_PROVIDES = PROJECT && !UNINSTALL
  ? {
      claudeSkills: fs.existsSync(path.join(USER, '.claude', 'skills', 'flow', 'SKILL.md')),
      agentSkills: fs.existsSync(path.join(USER, '.agents', 'skills', 'flow', 'SKILL.md')),
      hooks: userHasFlowHooks(),
      bridge: readOrEmpty(path.join(USER, '.claude', 'CLAUDE.md')).includes('## agent-flow — quy trình toàn cục'),
    }
  : {};
const COVERED_NOTE = 'đã có ở cấp người dùng — không thêm bản riêng cho dự án, gỡ bản cũ nếu có';

const PROJECT_EXCLUDES = ['/.claude/skills/flow', '/.claude/skills/flow-*', '/.agents/skills/flow', '/.agents/skills/flow-*', '/CLAUDE.local.md', '/.claude/settings.local.json'];

function isTracked(file) {
  return git(BASE, ['ls-files', '--error-unmatch', path.relative(BASE, file).split(path.sep).join('/')]).ok;
}

function agentOn(name) {
  return UNINSTALL || !CHOSEN_AGENTS || CHOSEN_AGENTS.includes(name);
}

function anyAgentOn(names) {
  return names.some(agentOn);
}

function resolvedSkills() {
  if (!CHOSEN_SKILLS) return null;
  const expanded = CHOSEN_SKILLS.flatMap((name) => (name === 'core' ? CORE_SKILLS : [name]));
  return new Set(['flow', ...expanded]);
}

const CLAUDE_MATCHERS = { session: 'startup|clear|compact', pretool: 'Bash|PowerShell|Read|Edit|Write|MultiEdit' };
const HOOK_TARGETS = PROJECT
  ? [{ agent: 'claude', label: 'Claude Code', file: path.join(BASE, '.claude', 'settings.local.json'), ...CLAUDE_MATCHERS }]
  : [
      { agent: 'claude', label: 'Claude Code', file: path.join(USER, '.claude', 'settings.json'), ...CLAUDE_MATCHERS },
      { agent: 'codex', label: 'Codex', file: path.join(USER, '.codex', 'hooks.json'), session: '', pretool: '' },
    ];

const MARK = 'agent-flow command';

function skillDescription(src) {
  const text = fs.readFileSync(path.join(src, 'SKILL.md'), 'utf8');
  const m = /^description:\s*(.*)$/m.exec(text);
  return (m ? m[1] : '').replace(/^["']|["']$/g, '').slice(0, 180);
}

function commandTargets(s) {
  const short = s.name === 'flow' ? 'start' : s.name.replace(/^flow-/, '');
  const desc = `${skillDescription(s.src).replace(/"/g, "'")} (${MARK})`;
  const ask = `Dùng skill \`${s.name}\` của FLOW (nếu chưa nạp: đọc ${path.join(s.src, 'SKILL.md').replace(/\\/g, '/')}) và làm đúng theo nó.`;
  return [
    {
      agent: 'gemini',
      label: 'Gemini',
      root: path.join(USER, '.gemini'),
      file: path.join(USER, '.gemini', 'commands', 'flow', `${short}.toml`),
      body: `description = "${desc}"\nprompt = """\n${ask}\nYêu cầu của người dùng: {{args}}\n"""\n`,
    },
    {
      agent: 'codex',
      label: 'Codex',
      root: path.join(USER, '.codex'),
      file: path.join(USER, '.codex', 'prompts', `${s.name}.md`),
      body: `---\ndescription: "${desc}"\nargument-hint: "[yêu cầu]"\n---\n\n${ask}\n\nYêu cầu của người dùng: $ARGUMENTS\n`,
    },
  ];
}

function commands() {
  const wanted = resolvedSkills();
  for (const s of skills()) {
    const removing = UNINSTALL || (wanted && !wanted.has(s.name));
    for (const t of commandTargets(s)) {
      if (!fs.existsSync(t.root) || !agentOn(t.agent)) continue;
      const cur = fs.existsSync(t.file) ? fs.readFileSync(t.file, 'utf8') : null;
      if (removing) {
        if (cur !== null && cur.includes(MARK)) {
          if (!DRY) fs.rmSync(t.file);
          log(`  − ${t.label}: ${t.file}`);
        }
        continue;
      }
      if (cur !== null && !cur.includes(MARK)) {
        log(`  ! ${t.label}: ${t.file} đã tồn tại và không phải của FLOW — BỎ QUA`);
        continue;
      }
      if (cur === t.body) continue;
      if (!DRY) {
        fs.mkdirSync(path.dirname(t.file), { recursive: true });
        fs.writeFileSync(t.file, t.body);
      }
      log(`  + ${t.label}: ${t.file}`);
    }
  }
}

function hooks() {
  const entry = path.join(HOME_DIR, 'bin', 'flow.mjs');
  for (const t of HOOK_TARGETS) {
    if (!agentOn(t.agent)) continue;
    const removing = UNINSTALL || (PROJECT && USER_PROVIDES.hooks);
    if (removing && !UNINSTALL) log(`  · ${t.label}: hook ${COVERED_NOTE}`);
    if (removing && !fs.existsSync(t.file)) continue;
    if (PROJECT && isTracked(t.file)) {
      log(`  ! ${t.label}: ${t.file} đang được git theo dõi — BỎ QUA, không sửa tệp của đội`);
      continue;
    }
    if (PROJECT && !DRY) fs.mkdirSync(path.dirname(t.file), { recursive: true });
    if (!PROJECT && !fs.existsSync(path.dirname(t.file))) {
      log(`  · ${t.label}: không có ${path.dirname(t.file)} — bỏ qua`);
      continue;
    }
    const raw = fs.existsSync(t.file) ? fs.readFileSync(t.file, 'utf8') : '{}';
    let json;
    try {
      json = JSON.parse(raw || '{}');
    } catch {
      log(`  ! ${t.label}: ${t.file} không phải JSON hợp lệ — BỎ QUA, không ghi đè`);
      continue;
    }
    json.hooks = json.hooks || {};
    for (const ev of ['SessionStart', 'PreToolUse']) {
      const list = Array.isArray(json.hooks[ev]) ? json.hooks[ev] : [];
      const cleaned = list
        .map((g) => ({ ...g, hooks: (g.hooks || []).filter((h) => !isFlowHookCommand(h?.command)) }))
        .filter((g) => g.hooks.length);
      if (!removing) {
        const matcher = ev === 'SessionStart' ? t.session : t.pretool;
        cleaned.push({ ...(matcher ? { matcher } : {}), hooks: [{ type: 'command', command: flowHookCommand(entry, ev === 'SessionStart' ? 'session' : 'pretool'), timeout: 10 }] });
      }
      if (cleaned.length) json.hooks[ev] = cleaned;
      else delete json.hooks[ev];
    }
    if (!Object.keys(json.hooks).length) delete json.hooks;
    if (PROJECT && removing && !Object.keys(json).length) {
      if (!DRY) fs.rmSync(t.file);
      log(`  − ${t.label}: ${t.file}`);
      continue;
    }
    const next = `${JSON.stringify(json, null, 2)}\n`;
    if (next === raw) {
      log(`  = ${t.label}: ${t.file}`);
      continue;
    }
    if (!DRY) {
      if (!PROJECT && raw && raw !== '{}' && !fs.existsSync(`${t.file}.pre-agent-flow.bak`)) fs.writeFileSync(`${t.file}.pre-agent-flow.bak`, raw);
      fs.writeFileSync(t.file, next);
    }
    log(`  ${removing ? '−' : '+'} ${t.label}: ${t.file}`);
  }
}

const SKILL_TARGETS = [
  { agents: ['claude'], label: 'Claude Code', dir: path.join(BASE, '.claude', 'skills'), covered: !!USER_PROVIDES.claudeSkills },
  { agents: ['codex', 'gemini'], label: 'Codex + Gemini (.agents/skills)', dir: path.join(BASE, '.agents', 'skills'), covered: !!USER_PROVIDES.agentSkills },
];

const BRIDGE_FILES = PROJECT
  ? [{ agent: 'claude', label: 'Claude Code', file: path.join(BASE, 'CLAUDE.local.md') }]
  : [
      { agent: 'claude', label: 'Claude Code', file: path.join(USER, '.claude', 'CLAUDE.md') },
      { agent: 'codex', label: 'Codex', file: path.join(USER, '.codex', 'AGENTS.md') },
      { agent: 'gemini', label: 'Gemini', file: path.join(USER, '.gemini', 'GEMINI.md') },
    ];

const BIN_DIR = path.join(USER, '.local', 'bin');
const VIA_PACKAGE_MANAGER = /[\\/]node_modules[\\/]/.test(HOME_DIR);
const BEGIN_PREFIX = '## agent-flow — quy trình toàn cục';
const BEGIN = `${BEGIN_PREFIX} (do flow install quản lý)`;
const END = '_(hết khối agent-flow)_';

const BRIDGE = `${BEGIN}

Bộ skill ${skills().map((x) => `\`${x.name}\``).join(', ')} nằm ở \`${HOME_DIR.replace(/\\/g, '/')}\`; công cụ \`flow\`. Cửa vào là skill \`flow\`.

- Thư mục làm việc (hoặc thư mục cha) có \`.flow/profile.json\` ⇒ trước khi sửa mã: nạp skill \`flow\`, chạy \`flow where\`, đọc \`.flow/PROJECT.md\`. Theo explore → plan → execute → post; người dùng sửa cách làm ⇒ \`flow-learn\` ngay.
- Không có \`.flow/\` ⇒ làm việc theo quy ước của repo; không tự khởi tạo — người dùng muốn join dự án thì dùng \`flow-init\` (đo quy ước bằng \`flow fingerprint\`, tự cấu hình theo đúng dự án).
- Quy ước mã / commit / PR / chú thích của một repo đọc từ \`.flow/profile.json\`, KHÔNG mang từ repo khác sang. Lớp sau thắng lớp trước: mặc định trung tính → sở thích ở \`~/.agent-flow/user.json\` → quy ước đo được và tệp chỉ dẫn của dự án → điều người dùng chốt (chỉ hỏi khi dự án chưa tự quy định).
- \`.flow/\` và \`CONTEXT.md\` module là local-only: không commit, không nhắc tên trong mã / commit / PR.
- Luật riêng của dự án (AGENTS.md / CLAUDE.md của repo) thắng bộ skill khi mâu thuẫn.

${END}
`;

const log = (...a) => console.log(...a);

function lstat(p) {
  try {
    return fs.lstatSync(p);
  } catch {
    return null;
  }
}

function linkTarget(p) {
  try {
    return path.resolve(fs.readlinkSync(p));
  } catch {
    return null;
  }
}

function isCurrentLink(p, src) {
  const t = linkTarget(p);
  return !!t && t.toLowerCase() === path.resolve(src).toLowerCase();
}

function isStaleLink(p, name) {
  const t = linkTarget(p);
  if (!t || !skills().some((s) => s.name === name)) return false;
  return !fs.existsSync(t) || ['flow.mjs', 'flowctl.mjs'].some((entry) => fs.existsSync(path.join(t, '..', '..', 'bin', entry)));
}

function projectExcludes() {
  const extra = skills()
    .map((s) => s.name)
    .filter((name) => name !== 'flow' && !name.startsWith('flow-'))
    .flatMap((name) => [`/.claude/skills/${name}`, `/.agents/skills/${name}`]);
  return [...PROJECT_EXCLUDES, ...extra];
}

function skills() {
  const dir = path.join(HOME_DIR, 'skills');
  return fs
    .readdirSync(dir, { withFileTypes: true })
    .filter((d) => d.isDirectory() && fs.existsSync(path.join(dir, d.name, 'SKILL.md')))
    .map((d) => ({ name: d.name, src: path.join(dir, d.name) }));
}

function stash(t, dst, name) {
  const root = PROJECT ? gitPath(BASE, 'flow-trash') : path.join(t.dir, '.trash');
  const kept = path.join(root, `${new Date().toISOString().replace(/[:.]/g, '-')}-${name}`);
  if (!DRY) {
    fs.mkdirSync(root, { recursive: true });
    fs.renameSync(dst, kept);
  }
  log(`  ↺ ${t.label}: cất ${dst} vào ${kept}`);
}

function linkSkills() {
  const wanted = resolvedSkills();
  for (const t of SKILL_TARGETS) {
    if (!anyAgentOn(t.agents)) continue;
    const removing = UNINSTALL || t.covered;
    if (t.covered) log(`  · ${t.label}: ${COVERED_NOTE}`);
    if (!DRY && !removing) fs.mkdirSync(t.dir, { recursive: true });
    let unchanged = 0;
    let changed = 0;
    let removed = 0;
    for (const s of skills()) {
      const dst = path.join(t.dir, s.name);
      const st = lstat(dst);
      const current = !!st && isCurrentLink(dst, s.src);
      const stale = !!st && !current && isStaleLink(dst, s.name);
      if (removing || (wanted && !wanted.has(s.name))) {
        if (current || stale) {
          if (!DRY) fs.rmSync(dst, { recursive: false, force: true });
          removed++;
        } else if (st && t.covered && !UNINSTALL) {
          if (ADOPT && st.isDirectory() && !st.isSymbolicLink()) {
            stash(t, dst, s.name);
            removed++;
          } else log(`  ! ${t.label}: ${dst} là bản chép skill ${s.name} của gói trong khi cấp người dùng đã có — BỎ QUA. Chạy \`flow install --scope project --adopt\` để cất đi.`);
        }
        continue;
      }
      if (current) {
        unchanged++;
        continue;
      }
      if (st && !stale) {
        if (!ADOPT || !st.isDirectory() || st.isSymbolicLink()) {
          log(`  ! ${t.label}: ${dst} là thư mục riêng trùng tên skill ${s.name} của gói, không theo phiên bản gói — BỎ QUA. Chạy \`flow install --adopt\` để cất vào .trash và nối bản của gói.`);
          continue;
        }
        stash(t, dst, s.name);
      }
      if (stale && !DRY) fs.rmSync(dst, { recursive: false, force: true });
      if (!DRY) fs.symlinkSync(s.src, dst, 'junction');
      changed++;
    }
    if (removing) log(`  − ${t.label}: gỡ ${removed} skill`);
    else log(`  ✓ ${t.label}: nối mới ${changed} · giữ nguyên ${unchanged} · gỡ ${removed} skill`);
  }
}

function removeRetiredShims() {
  for (const name of ['flowctl', 'flowctl.cmd']) {
    const file = path.join(BIN_DIR, name);
    if (!fs.existsSync(file) || !fs.readFileSync(file, 'utf8').includes('flowctl.mjs')) continue;
    if (!DRY) fs.rmSync(file);
    log(`  − tên lệnh cũ ${file}`);
  }
}

function writeShims() {
  removeRetiredShims();
  const entry = path.join(HOME_DIR, 'bin', 'flow.mjs');
  const sh = path.join(BIN_DIR, 'flow');
  const cmd = path.join(BIN_DIR, 'flow.cmd');
  const shBody = `#!/bin/sh\nexec node "${entry.replace(/\\/g, '/')}" "$@"\n`;
  const cmdBody = `@node "${entry}" %*\r\n`;
  for (const [file, body] of [
    [sh, shBody],
    [cmd, cmdBody],
  ]) {
    const cur = fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : null;
    if (VIA_PACKAGE_MANAGER && !UNINSTALL) {
      if (cur !== null && cur.includes('flow.mjs')) {
        if (!DRY) fs.rmSync(file);
        log(`  − bản cũ ${file}`);
      }
      continue;
    }
    if (UNINSTALL) {
      if (cur !== null && cur.includes('flow.mjs')) {
        if (!DRY) fs.rmSync(file);
        log(`  − ${file}`);
      }
      continue;
    }
    if (cur !== null && !cur.includes('flow.mjs')) {
      log(`  ! ${file} đã tồn tại và không phải của FLOW — BỎ QUA`);
      continue;
    }
    if (cur === body) {
      log(`  = ${file}`);
      continue;
    }
    if (!DRY) {
      fs.mkdirSync(BIN_DIR, { recursive: true });
      fs.writeFileSync(file, body);
      if (file === sh) fs.chmodSync(file, 0o755);
    }
    log(`  + ${file}`);
  }
  const onPath = (process.env.PATH || '').split(path.delimiter).some((p) => path.resolve(p).toLowerCase() === BIN_DIR.toLowerCase());
  if (!onPath && !UNINSTALL && !VIA_PACKAGE_MANAGER) log(`  ⚠️ ${BIN_DIR} chưa có trong PATH — thêm vào, hoặc gọi: node "${entry}"`);
}

function bridges() {
  const re = new RegExp(`\\n*${escapeRegExp(BEGIN_PREFIX)}[^\\n]*[\\s\\S]*?${escapeRegExp(END)}\\n?`);
  for (const b of BRIDGE_FILES) {
    if (!agentOn(b.agent)) continue;
    if (!fs.existsSync(path.dirname(b.file))) {
      log(`  · ${b.label}: không có ${path.dirname(b.file)} — bỏ qua`);
      continue;
    }
    if (PROJECT && isTracked(b.file)) {
      log(`  ! ${b.label}: ${b.file} đang được git theo dõi — BỎ QUA, không sửa tệp của đội`);
      continue;
    }
    const cur = fs.existsSync(b.file) ? fs.readFileSync(b.file, 'utf8') : '';
    const removing = UNINSTALL || NO_BRIDGE || (PROJECT && USER_PROVIDES.bridge);
    if (PROJECT && USER_PROVIDES.bridge) log(`  · ${b.label}: khối chỉ dẫn ${COVERED_NOTE}`);
    let next;
    if (removing) {
      next = cur.replace(re, '\n');
      if (next.trim() === cur.trim()) continue;
      next = next.replace(/\n{3,}$/, '\n\n').replace(/\s+$/, '\n');
      if (PROJECT && !next.trim()) {
        if (!DRY) fs.rmSync(b.file);
        log(`  − ${b.label}: ${b.file}`);
        continue;
      }
    } else if (re.test(cur)) {
      next = cur.replace(re, `\n\n${BRIDGE}`);
    } else {
      next = `${cur.replace(/\s+$/, '')}${cur.trim() ? '\n\n' : ''}${BRIDGE}`;
    }
    if (next === cur) {
      log(`  = ${b.label}: ${b.file}`);
      continue;
    }
    if (!DRY) {
      if (!PROJECT && cur && !fs.existsSync(`${b.file}.pre-agent-flow.bak`)) fs.writeFileSync(`${b.file}.pre-agent-flow.bak`, cur);
      fs.writeFileSync(b.file, next);
    }
    log(`  ${removing ? '−' : '+'} ${b.label}: ${b.file}`);
  }
}

function updateProjectExcludes() {
  const file = gitPath(BASE, 'info/exclude');
  if (!file) return;
  const changed = writeExcludeBlock(file, { begin: PROJECT_EXCLUDE_BEGIN, end: PROJECT_EXCLUDE_END, patterns: UNINSTALL ? [] : projectExcludes(), dryRun: DRY });
  log(`  ${changed ? (UNINSTALL ? '−' : '+') : '='} ${file}`);
}

function removeEmptyProjectFolders() {
  if (DRY) return;
  for (const relative of [['.claude', 'skills'], ['.claude'], ['.agents', 'skills'], ['.agents']]) {
    try {
      fs.rmdirSync(path.join(BASE, ...relative));
    } catch {
      continue;
    }
  }
}

function rejectBadInput() {
  const badAgents = (CHOSEN_AGENTS || []).filter((name) => !KNOWN_AGENTS.includes(name));
  const known = new Set(skills().map((s) => s.name));
  const badSkills = (CHOSEN_SKILLS || []).filter((name) => name !== 'core' && !known.has(name));
  const problems = [];
  if (SCOPE !== 'user' && SCOPE !== 'project') problems.push(`--scope chỉ nhận user hoặc project, không nhận: ${SCOPE}.`);
  if (PROJECT && !PROJECT_ROOT) problems.push('--scope project cần chạy trong một git repo. Hãy cd vào repo, hoặc dùng --dir <thư mục>.');
  if (CHOSEN_AGENTS && !CHOSEN_AGENTS.length) problems.push(`--agents cần ít nhất một trong: ${KNOWN_AGENTS.join(', ')}.`);
  if (badAgents.length) problems.push(`Agent lạ: ${badAgents.join(', ')}. Dùng: ${KNOWN_AGENTS.join(', ')}.`);
  if (CHOSEN_SKILLS && !CHOSEN_SKILLS.length) problems.push('--skills cần ít nhất một tên, hoặc core.');
  if (badSkills.length) problems.push(`Skill lạ: ${badSkills.join(', ')}.`);
  if (!UNINSTALL && !DRY && runsFromNpxCache(HOME_DIR)) {
    problems.push('Không nối skill từ cache của npx vì thư mục đó là tạm. Chạy npx flow-harness không kèm tham số, hoặc cài toàn cục: npm install -g flow-harness.');
  }
  for (const problem of problems) log(problem);
  return problems.length > 0;
}

if (rejectBadInput()) process.exit(2);

const { version: VERSION } = JSON.parse(fs.readFileSync(path.join(HOME_DIR, 'package.json'), 'utf8'));
const banner = UNINSTALL ? '' : renderBanner({ lang: pickLanguage(process.env, undefined), version: VERSION, cwd: process.cwd(), isTTY: !!process.stdout.isTTY, columns: process.stdout.columns || 80, env: process.env });
if (banner) log(banner);
log(`${UNINSTALL ? 'Gỡ cài đặt' : 'Cài đặt'} từ ${HOME_DIR}${DRY ? ' (dry-run)' : ''}`);
if (PROJECT) log(`Phạm vi: chỉ dự án ${BASE}`);
log('Skill:');
linkSkills();
if (!PROJECT) {
  log('Lệnh flow:');
  writeShims();
  log('Lệnh slash (Gemini /flow:<x> · Codex /prompts:flow-<x>; Claude Code gọi thẳng /flow-<x>):');
  commands();
}
log(PROJECT ? 'Khối chỉ dẫn riêng của bạn trong dự án:' : 'Khối chỉ dẫn toàn cục:');
bridges();
if (HOOKS || UNINSTALL) {
  log('Hook (SessionStart nạp lại trạng thái · PreToolUse chặn ghi nhánh được bảo vệ và lệnh test vượt testBudget):');
  hooks();
}
if (PROJECT) {
  log('Giữ ngoài git (.git/info/exclude):');
  updateProjectExcludes();
  if (UNINSTALL) removeEmptyProjectFolders();
}
if (!UNINSTALL) {
  log('');
  log('Xong. Mở phiên CLI mới để thấy skill (Gemini: /skills reload). Kiểm: `flow help`.');
  if (PROJECT) log('Gỡ khỏi dự án này: flow uninstall --scope project');
  if (!HOOKS && !(PROJECT ? USER_PROVIDES.hooks : userHasFlowHooks())) log('Hook chưa cài. Tự chạy: flow install --hooks (SessionStart nạp lại trạng thái sau nén · PreToolUse chặn ghi nhánh được bảo vệ và lệnh test vượt testBudget, cho Claude Code + Codex).');
  if (VIA_PACKAGE_MANAGER) log('Trước khi gỡ gói: chạy flow uninstall, rồi npm uninstall -g flow-harness.');
}
