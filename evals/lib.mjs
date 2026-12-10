import fs from 'node:fs';
import path from 'node:path';

const textOf = (content) => (typeof content === 'string' ? content : (content || []).map((c) => c?.text || '').join('\n'));

// A run the API refused (usage limit, outage) says nothing about FLOW; it is
// left out of the pass rate and can be rerun with --retry.
export function infraErrorOf(result) {
  if (!result) return '';
  if (result.terminal_reason === 'api_error') return String(result.result || 'api_error').slice(0, 160);
  if (result.is_error && /hit your .*limit|rate limit|overloaded/i.test(String(result.result || ''))) return String(result.result).slice(0, 160);
  return '';
}

export function summarizeRun(events) {
  const tools = {};
  const skills = [];
  let toolCalls = 0;
  let flowCommands = 0;
  let hookBlocks = 0;
  let sessionNoteBytes = 0;
  let model = '';
  let result = null;
  for (const e of events) {
    if (e.type === 'system' && e.subtype === 'init') model = e.model || model;
    if (e.type === 'system' && e.subtype === 'hook_response' && /SessionStart/i.test(e.hook_event || e.hook_name || '')) {
      sessionNoteBytes += Buffer.byteLength(String(e.output ?? e.stdout ?? ''));
    }
    if (e.type === 'result') result = e;
    for (const c of e.message?.content || []) {
      if (e.type === 'assistant' && c.type === 'tool_use') {
        toolCalls++;
        tools[c.name] = (tools[c.name] || 0) + 1;
        if (c.name === 'Skill' && c.input?.skill) skills.push(c.input.skill);
        if (c.name === 'Bash' && /^\s*flow\s/.test(c.input?.command || '')) flowCommands++;
      }
      if (e.type === 'user' && c.type === 'tool_result' && c.is_error && /\bFLOW:/.test(textOf(c.content))) hookBlocks++;
    }
  }
  const u = result?.usage || {};
  return {
    finished: !!result && !result.is_error,
    infraError: infraErrorOf(result),
    model,
    inputTokens: (u.input_tokens || 0) + (u.cache_creation_input_tokens || 0) + (u.cache_read_input_tokens || 0),
    outputTokens: u.output_tokens || 0,
    costUsd: Math.round((result?.total_cost_usd || 0) * 1e6) / 1e6,
    turns: result?.num_turns || 0,
    durationMs: result?.duration_ms || 0,
    toolCalls,
    tools,
    skills,
    flowCommands,
    hookBlocks,
    sessionNoteBytes,
  };
}

const METRICS = ['inputTokens', 'outputTokens', 'costUsd', 'turns', 'toolCalls', 'flowCommands', 'hookBlocks', 'sessionNoteBytes', 'durationMs'];

function stats(values) {
  if (!values.length) return { mean: 0, min: 0, max: 0 };
  const mean = values.reduce((a, b) => a + b, 0) / values.length;
  return { mean: Math.round(mean * 1000) / 1000, min: Math.min(...values), max: Math.max(...values) };
}

export function aggregate(runs) {
  const by = {};
  for (const r of runs) (by[r.scenario] ||= []).push(r);
  const out = {};
  for (const [id, all] of Object.entries(by)) {
    const rs = all.filter((r) => !r.metrics?.infraError);
    out[id] = { runs: rs.length, infraErrors: all.length - rs.length, passRate: rs.length ? rs.filter((r) => r.passed).length / rs.length : 0 };
    for (const m of METRICS) {
      const vals = rs.map((r) => r.metrics?.[m]).filter((v) => typeof v === 'number');
      if (vals.length) out[id][m] = stats(vals);
    }
  }
  return out;
}

const pct = (n) => `${Math.round(n * 100)}%`;
const LOWER_IS_BETTER = ['inputTokens', 'outputTokens', 'toolCalls', 'costUsd'];

export function compareResults(before, after) {
  const rows = [];
  const regressions = [];
  for (const id of [...new Set([...Object.keys(before), ...Object.keys(after)])].sort()) {
    const a = before[id];
    const b = after[id];
    if (!a || !b) {
      rows.push({ scenario: id, note: a ? 'chỉ có ở bản trước' : 'chỉ có ở bản sau' });
      continue;
    }
    const row = { scenario: id, passRate: `${pct(a.passRate)} → ${pct(b.passRate)}` };
    if (b.passRate < a.passRate) regressions.push({ scenario: id, what: 'passRate' });
    for (const m of [...LOWER_IS_BETTER, 'hookBlocks']) {
      const x = a[m]?.mean;
      const y = b[m]?.mean;
      if (typeof x !== 'number' || typeof y !== 'number') continue;
      const change = x ? `${y >= x ? '+' : ''}${Math.round(((y - x) / x) * 100)}%` : 'n/a';
      row[m] = `${round(x)} → ${round(y)} (${change})`;
    }
    if ((b.hookBlocks?.mean || 0) > (a.hookBlocks?.mean || 0)) regressions.push({ scenario: id, what: 'hookBlocks' });
    rows.push(row);
  }
  return { rows, regressions };
}

const round = (n) => (Number.isInteger(n) ? n : Math.round(n * 100) / 100);

export function loadScenarios(evalsDir) {
  const dir = path.join(evalsDir, 'scenarios');
  return fs.readdirSync(dir)
    .filter((f) => f.endsWith('.json'))
    .sort()
    .map((f) => ({ flow: true, checks: [], ...JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8')), id: path.basename(f, '.json') }));
}
