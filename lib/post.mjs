// `flow post --check`: the mechanical half of closing a task. Each step runs
// the CLI's own command in a child process, so its output and exit code are
// exactly what the agent would see running it by hand.
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseDecisions, parseTasks, readPlans } from './store.mjs';
import { openFlow } from './workspace.mjs';
import { readText } from './util.mjs';

const CLI = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', 'bin', 'flow.mjs');
const LIVE = new Set(['EXECUTING', 'VERIFYING']);

const lastLines = (text, n) =>
  String(text)
    .split('\n')
    .map((l) => l.trim())
    .filter((l) => l && !/^Log đầy đủ/.test(l))
    .slice(-n);

export function planProblems(flow) {
  const out = [];
  for (const pl of readPlans(flow.paths.plans).filter((x) => x.bucket === 'active' && LIVE.has(x.status))) {
    const text = readText(pl.file) || '';
    const open = parseTasks(text).filter((t) => t.open && !t.placeholder);
    const decisions = parseDecisions(text).filter((d) => d.open && !d.placeholder);
    const parts = [];
    if (open.length) parts.push(`${open.length} task còn mở (${open.slice(0, 3).map((t) => t.id).join(', ')})`);
    if (decisions.length) parts.push(`${decisions.length} quyết định chưa chốt`);
    if (parts.length) out.push(`${pl.slug}: ${parts.join(', ')}`);
  }
  return out;
}

export function runPostCheck(cwd, { base = '' } = {}, { run = spawnSync } = {}) {
  const flow = openFlow(cwd);
  const scope = base ? ['--base', base] : ['--changed'];
  const call = (...args) => {
    const r = run(process.execPath, [CLI, ...args], { cwd, encoding: 'utf8', env: process.env });
    return { status: r.status ?? 1, out: `${r.stdout || ''}${r.stderr || ''}` };
  };
  const sized = call('size', ...scope, '--json');
  let size = { size: '?', reasons: [] };
  try {
    size = JSON.parse(sized.out);
  } catch {
    // leave the size unknown; the other steps still run
  }
  const rows = [];
  const step = (name, what, args) => {
    const r = call(...args);
    rows.push({ name, what, ok: r.status === 0, detail: r.status === 0 ? '' : lastLines(r.out, 3).join(' · ') });
  };
  step('verify', size.size === 'L' ? 'verify --full (cỡ L)' : 'verify theo tệp đổi', ['verify', ...(size.size === 'L' ? ['--full'] : base ? ['--base', base] : [])]);
  step('check', 'bí mật, chú thích, lộ harness, tên, DRY', ['check', ...(base ? ['--base', base] : [])]);
  const ctx = call('context', 'missing', ...scope, '--strict');
  const missing = ctx.out.split('\n').filter((l) => l.startsWith('✗')).map((l) => l.slice(2).split(/\s+/)[0]);
  // Advisory: writing context for every touched module costs more than the
  // change itself on small tasks; flow-post decides whether it is worth it.
  rows.push({ name: 'context', what: 'module đã chạm có CONTEXT.md', advisory: true, ok: ctx.status === 0, detail: ctx.status === 0 ? '' : `thiếu: ${missing.join(', ') || lastLines(ctx.out, 1).join('')}` });
  const plans = planProblems(flow);
  rows.push({ name: 'plan', what: 'plan đang chạy đã hết task và quyết định', ok: !plans.length, detail: plans.join(' · ') });
  return { size, rows, ok: rows.every((r) => r.ok || r.advisory) };
}

export function cmdPost(cwd, opts, log = console.log) {
  if (!opts.check) {
    log('flow post --check [--base <nhánh gốc>]: chạy phần máy kiểm được của bước đóng việc. Phần còn lại theo skill flow-post.');
    return 0;
  }
  if (!openFlow(cwd, { required: false })) {
    log('Thư mục này chưa dùng FLOW (không có .flow/). Làm theo quy ước sẵn có của repo.');
    return 0;
  }
  const { size, rows, ok } = runPostCheck(cwd, { base: typeof opts.base === 'string' ? opts.base : '' });
  if (opts.json) {
    log(JSON.stringify({ size: size.size, ok, rows }, null, 2));
    return ok ? 0 : 1;
  }
  log(`flow post --check · Cỡ ${size.size}${size.review ? ' · plan cần người dùng duyệt' : ''}`);
  for (const r of rows) log(`${r.ok ? '✓' : r.advisory ? '⚠' : '✗'} ${r.name.padEnd(7)} ${r.what}${r.detail ? ` — ${r.detail}` : ''}`);
  const advice = rows.filter((r) => !r.ok && r.advisory);
  if (advice.length) log(`\n⚠ chỉ là gợi ý, không chặn: ${advice.map((r) => r.name).join(', ')}. Việc cỡ S thì thường bỏ qua; module được sửa nhiều thì nên viết.`);
  log(ok ? '\nPhần máy kiểm đã đạt.' : `\n${rows.filter((r) => !r.ok && !r.advisory).length} mục trượt. Sửa mã cho qua, không nới công cụ; chạy lại lệnh này.`);
  log('Còn phần phán đoán (skill flow-post): nghiệm thu thật theo `flow gates --changed --print post`, review cả nhánh, cập nhật ngữ cảnh, ma sát, giao.');
  return ok ? 0 : 1;
}
