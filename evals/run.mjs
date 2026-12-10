#!/usr/bin/env node
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { aggregate, compareResults, loadScenarios, summarizeRun } from './lib.mjs';

const EVALS = import.meta.dirname;
const RESULTS = path.join(EVALS, 'results');
const RUN_TIMEOUT_MS = 25 * 60_000;
const CHECK_TIMEOUT_MS = 120_000;
const CHECK_ENV = Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith('NODE_TEST')));

const USAGE = `node evals/run.mjs [--only a,b] [--runs n] [--jobs n] [--model m] [--label x] [--keep]
node evals/run.mjs --self-check          every scenario must FAIL on the untouched repo
node evals/run.mjs --compare a.json b.json
node evals/run.mjs --retry result.json  rerun only the runs the API refused, keep the rest`;

function parseArgs(argv) {
  const opts = { runs: 1, jobs: 2, only: [], label: '' };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--runs') opts.runs = Number(argv[++i]);
    else if (a === '--jobs') opts.jobs = Number(argv[++i]);
    else if (a === '--only') opts.only = argv[++i].split(',');
    else if (a === '--model') opts.model = argv[++i];
    else if (a === '--label') opts.label = argv[++i];
    else if (a === '--keep') opts.keep = true;
    else if (a === '--self-check') opts.selfCheck = true;
    else if (a === '--compare') opts.compare = [argv[++i], argv[++i]];
    else if (a === '--retry') opts.retry = argv[++i];
    else if (a === '--help' || a === '-h') opts.help = true;
    else throw new Error(`unknown option ${a}\n${USAGE}`);
  }
  return opts;
}

function sh(cwd, cmd, args, extra = {}) {
  const r = spawnSync(cmd, args, { cwd, encoding: 'utf8', ...extra });
  if (r.status !== 0) throw new Error(`${cmd} ${args.join(' ')} failed in ${cwd}\n${r.stdout}${r.stderr}`);
  return r.stdout.trim();
}

const flowBin = process.env.FLOW_EVAL_BIN;
const flow = (cwd, args) => (flowBin ? sh(cwd, process.execPath, [flowBin, ...args]) : sh(cwd, 'flow', args));

function gitInit(dir) {
  sh(dir, 'git', ['init', '-q', '-b', 'main']);
  sh(dir, 'git', ['config', 'user.email', 'eval@example.invalid']);
  sh(dir, 'git', ['config', 'user.name', 'eval']);
  sh(dir, 'git', ['add', '-A']);
  sh(dir, 'git', ['commit', '-qm', 'chore: start']);
}

const overlay = (name, dir) => fs.cpSync(path.join(EVALS, 'overlays', name), dir, { recursive: true });

export function prepare(scenario, base) {
  const work = path.join(base, scenario.fixture);
  fs.cpSync(path.join(EVALS, 'fixtures', scenario.fixture), work, { recursive: true });
  for (const o of scenario.overlays || []) overlay(o, work);
  const repos = scenario.repos?.length ? scenario.repos.map((r) => path.join(work, r)) : [work];
  for (const r of repos) gitInit(r);
  if (scenario.flow) {
    flow(work, ['init']);
    for (const rule of scenario.rules || []) {
      flow(work, ['rules', 'new', '--title', rule.title, '--type', rule.type || 'invariant', '--severity', rule.severity || 'high', '--scope', rule.scope || '**']);
    }
  }
  for (const step of scenario.afterInit || []) {
    if (step.branch) sh(work, 'git', ['switch', '-qc', step.branch]);
    for (const o of step.overlays || []) overlay(o, work);
    sh(work, 'git', ['add', '-A']);
    sh(work, 'git', ['commit', '-qm', step.commit]);
  }
  for (const p of scenario.plans || []) {
    const text = fs.readFileSync(path.join(EVALS, 'plans', p), 'utf8');
    const created = /^created:\s*(\S+)/m.exec(text)?.[1] || '2026-01-01';
    const dest = path.join(work, '.flow', 'plans', 'active', `PLAN--${created}--${path.basename(p, '.md')}.md`);
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.writeFileSync(dest, text);
  }
  if (scenario.plans?.length) flow(work, ['reindex']);
  return work;
}

function runChecks(scenario, work) {
  const hidden = path.join(EVALS, 'hidden', scenario.id);
  if (fs.existsSync(hidden)) fs.cpSync(hidden, work, { recursive: true });
  return scenario.checks.map((c) => {
    const r = spawnSync('bash', ['-c', c.run], { cwd: work, encoding: 'utf8', timeout: CHECK_TIMEOUT_MS, env: CHECK_ENV });
    return { name: c.name, passed: r.status === 0, output: `${r.stdout || ''}${r.stderr || ''}`.slice(-1500) };
  });
}

function runAgent(prompt, work, transcript, model) {
  const args = ['-p', prompt, '--output-format', 'stream-json', '--verbose', '--dangerously-skip-permissions'];
  if (model) args.push('--model', model);
  return new Promise((resolve) => {
    const out = fs.createWriteStream(transcript);
    const child = spawn('claude', args, { cwd: work, stdio: ['ignore', 'pipe', 'pipe'] });
    let err = '';
    child.stdout.pipe(out);
    child.stderr.on('data', (d) => { err += d; });
    const timer = setTimeout(() => child.kill('SIGTERM'), RUN_TIMEOUT_MS);
    child.on('close', (code) => {
      clearTimeout(timer);
      out.end(() => resolve({ code, stderr: err.slice(-2000) }));
    });
  });
}

function readTranscript(file) {
  return fs.readFileSync(file, 'utf8').split('\n').filter(Boolean).flatMap((line) => {
    try {
      return [JSON.parse(line)];
    } catch {
      return [];
    }
  });
}

function forgetSession(work) {
  const config = process.env.CLAUDE_CONFIG_DIR || path.join(os.homedir(), '.claude');
  const encoded = fs.realpathSync(work).replace(/[^a-zA-Z0-9]/g, '-');
  const dir = path.join(config, 'projects', encoded);
  if (encoded.length > 20 && fs.existsSync(dir)) fs.rmSync(dir, { recursive: true, force: true });
}

async function runOne(scenario, n, opts, stamp) {
  const base = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), `flow-eval-${scenario.id}-`)));
  const work = prepare(scenario, base);
  const transcript = path.join(RESULTS, stamp, `${scenario.id}-${n}.jsonl`);
  const started = Date.now();
  const agent = await runAgent(scenario.prompt, work, transcript, opts.model);
  const metrics = summarizeRun(readTranscript(transcript));
  const checks = runChecks(scenario, work);
  const passed = metrics.finished && checks.every((c) => c.passed);
  if (!opts.keep) {
    forgetSession(work);
    fs.rmSync(base, { recursive: true, force: true });
  }
  const verdict = metrics.infraError ? 'LỖI API' : passed ? 'ĐẠT ' : 'TRƯỢT';
  const line = `${verdict} ${scenario.id}#${n} · ${Math.round(metrics.inputTokens / 1000)}k vào · ${metrics.toolCalls} công cụ · ${Math.round((Date.now() - started) / 1000)}s${opts.keep ? ` · ${work}` : ''}`;
  console.log(line);
  if (metrics.infraError) console.log(`      ${metrics.infraError}`);
  else for (const c of checks.filter((x) => !x.passed)) console.log(`      ✗ ${c.name}`);
  return { scenario: scenario.id, run: n, passed, exitCode: agent.code, stderr: agent.stderr, checks, metrics };
}

async function pool(tasks, size) {
  const results = [];
  let next = 0;
  await Promise.all(Array.from({ length: Math.max(1, size) }, async () => {
    while (next < tasks.length) {
      const i = next++;
      results[i] = await tasks[i]();
    }
  }));
  return results;
}

function selectScenarios(only) {
  const all = loadScenarios(EVALS);
  const picked = only.length ? all.filter((s) => only.includes(s.id)) : all;
  const unknown = only.filter((id) => !all.some((s) => s.id === id));
  if (unknown.length) throw new Error(`unknown scenario: ${unknown.join(', ')}`);
  return picked;
}

function applySolution(id, work) {
  const dir = path.join(EVALS, 'solutions', id);
  if (!fs.existsSync(dir)) return false;
  for (const entry of fs.readdirSync(dir)) {
    if (entry.endsWith('.sh')) continue;
    fs.cpSync(path.join(dir, entry), path.join(work, entry), { recursive: true });
  }
  for (const script of fs.readdirSync(dir).filter((e) => e.endsWith('.sh'))) sh(work, 'bash', [path.join(dir, script)]);
  return true;
}

function withWork(s, fn) {
  const base = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), `flow-eval-check-${s.id}-`)));
  try {
    return fn(prepare(s, base));
  } finally {
    fs.rmSync(base, { recursive: true, force: true });
  }
}

function selfCheck(only) {
  let bad = 0;
  for (const s of selectScenarios(only)) {
    const failing = withWork(s, (work) => runChecks(s, work).filter((c) => !c.passed).map((c) => c.name));
    if (!failing.length) bad++;
    console.log(`${failing.length ? '✓' : '✗'} ${s.id} chưa sửa: ${failing.length ? `trượt (${failing.join('; ')})` : 'ĐẠT — kịch bản không đo được gì'}`);
    const solved = withWork(s, (work) => (applySolution(s.id, work) ? runChecks(s, work) : null));
    if (!solved) {
      bad++;
      console.log(`✗ ${s.id} lời giải mẫu: thiếu evals/solutions/${s.id}`);
      continue;
    }
    const wrong = solved.filter((c) => !c.passed);
    if (wrong.length) bad++;
    console.log(`${wrong.length ? '✗' : '✓'} ${s.id} lời giải mẫu: ${wrong.length ? `vẫn trượt — tiêu chí sai?\n${wrong.map((c) => `      ${c.name}: ${c.output.trim().split('\n').slice(-6).join(' | ')}`).join('\n')}` : 'đạt mọi tiêu chí'}`);
  }
  return bad ? 1 : 0;
}

function printCompare(fileA, fileB) {
  const [a, b] = [fileA, fileB].map((f) => JSON.parse(fs.readFileSync(f, 'utf8')));
  const { rows, regressions } = compareResults(a.aggregate, b.aggregate);
  console.log(`${a.flowVersion} (${a.label || a.stamp}) → ${b.flowVersion} (${b.label || b.stamp})\n`);
  console.log('| kịch bản | đạt | token vào | token ra | công cụ | chặn | USD |');
  console.log('|---|---|---|---|---|---|---|');
  for (const r of rows) console.log(`| ${r.scenario} | ${r.passRate || r.note} | ${r.inputTokens || ''} | ${r.outputTokens || ''} | ${r.toolCalls || ''} | ${r.hookBlocks || ''} | ${r.costUsd || ''} |`);
  console.log(regressions.length ? `\nLùi: ${regressions.map((r) => `${r.scenario} ${r.what}`).join(', ')}` : '\nKhông có chỉ số chất lượng nào lùi.');
  return regressions.length ? 1 : 0;
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.help) return console.log(USAGE);
  if (opts.compare) return printCompare(...opts.compare);
  if (opts.selfCheck) return selfCheck(opts.only);
  const previous = opts.retry ? JSON.parse(fs.readFileSync(opts.retry, 'utf8')) : null;
  for (const r of previous?.runs || []) {
    const t = path.join(RESULTS, previous.stamp, `${r.scenario}-${r.run}.jsonl`);
    if (r.metrics && r.metrics.infraError === undefined && fs.existsSync(t)) r.metrics.infraError = summarizeRun(readTranscript(t)).infraError;
  }
  const scenarios = selectScenarios(previous ? [...new Set(previous.runs.map((r) => r.scenario))] : opts.only);
  const flowVersion = flow(EVALS, ['--version']);
  if (previous) opts.label = opts.label || previous.label;
  if (previous && previous.flowVersion !== flowVersion) throw new Error(`--retry: ${opts.retry} measured flow ${previous.flowVersion}, installed is ${flowVersion}`);
  const claudeVersion = sh(EVALS, 'claude', ['--version']);
  const stamp = `${new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19)}-${flowVersion}${opts.label ? `-${opts.label}` : ''}`;
  fs.mkdirSync(path.join(RESULTS, stamp), { recursive: true });
  console.log(`flow ${flowVersion} · ${claudeVersion} · ${scenarios.length} kịch bản × ${opts.runs} lần · song song ${opts.jobs}`);
  const kept = previous ? previous.runs.filter((r) => !r.metrics?.infraError) : [];
  const todo = previous
    ? previous.runs.filter((r) => r.metrics?.infraError).map((r) => [scenarios.find((s) => s.id === r.scenario), r.run])
    : scenarios.flatMap((s) => Array.from({ length: opts.runs }, (_, i) => [s, i + 1]));
  if (previous) console.log(`--retry: giữ ${kept.length} lượt, chạy lại ${todo.length} lượt bị API từ chối`);
  const fresh = await pool(todo.map(([s, n]) => () => runOne(s, n, opts, stamp)), opts.jobs);
  const runs = [...kept, ...fresh].sort((a, b) => a.scenario.localeCompare(b.scenario) || a.run - b.run);
  const report = { stamp, label: opts.label, retriedFrom: previous?.stamp, flowVersion, claudeVersion, model: opts.model || runs[0]?.metrics.model || '', runs, aggregate: aggregate(runs) };
  const file = path.join(RESULTS, `${stamp}.json`);
  fs.writeFileSync(file, `${JSON.stringify(report, null, 1)}\n`);
  console.log(`\nKết quả: ${path.relative(process.cwd(), file)}`);
  const refused = runs.filter((r) => r.metrics?.infraError).length;
  if (refused) console.log(`${refused} lượt bị API từ chối — không tính vào tỉ lệ đạt. Chạy lại: node evals/run.mjs --retry ${path.relative(process.cwd(), file)}`);
  return runs.every((r) => r.passed || r.metrics?.infraError) && !refused ? 0 : 1;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  main().then((code) => { process.exitCode = code || 0; }, (e) => { console.error(e.message); process.exitCode = 2; });
}
