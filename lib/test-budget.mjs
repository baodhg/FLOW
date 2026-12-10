import fs from 'node:fs';
import path from 'node:path';
import { git, gitRoot, headCommit, readText, writeText } from './util.mjs';

const MODES = ['off', 'warn', 'block'];
const HISTORY = 20;

function compile(pattern) {
  try {
    return new RegExp(pattern);
  } catch {
    return null;
  }
}

function matches(pattern, command) {
  return compile(pattern)?.test(command) ?? false;
}

function because(rule) {
  return rule.why ? ` (${rule.why})` : '';
}

export function budgetProblems(budget) {
  const problems = [];
  if (!budget) return problems;
  if (budget.mode !== undefined && !MODES.includes(budget.mode)) problems.push(`testBudget.mode must be one of ${MODES.join(' | ')}`);
  const shapes = { heavy: ['match'], once: ['match'], require: ['match', 'with'] };
  for (const [group, required] of Object.entries(shapes)) {
    for (const [index, rule] of (budget[group] || []).entries()) {
      for (const key of required) {
        if (typeof rule?.[key] !== 'string') problems.push(`testBudget.${group}[${index}].${key} is missing`);
        else if (!compile(rule[key])) problems.push(`testBudget.${group}[${index}].${key} is not a valid regex: ${rule[key]}`);
      }
      for (const pattern of rule?.narrow || []) {
        if (!compile(pattern)) problems.push(`testBudget.${group}[${index}].narrow is not a valid regex: ${pattern}`);
      }
    }
  }
  return problems;
}

export function decideTestBudget(command, budget, { onceState } = {}) {
  if (!budget?.mode || budget.mode === 'off') return null;
  for (const [index, rule] of (budget.once || []).entries()) {
    if (!matches(rule.match, command)) continue;
    const state = onceState ? onceState(index) : { clean: true, ranAtHead: false };
    if (!state.clean) {
      return { verdict: 'deny', message: `This suite runs only on this machine${because(rule)} and only once, after everything is committed; the working tree still has uncommitted changes.` };
    }
    if (state.ranAtHead) {
      return { verdict: 'deny', message: `This suite already ran at commit ${String(state.head || '').slice(0, 7)}${because(rule)}. Run it again only after a new commit.` };
    }
    return { verdict: 'once', index };
  }
  for (const rule of budget.heavy || []) {
    if (!matches(rule.match, command)) continue;
    if ((rule.narrow || []).some((pattern) => matches(pattern, command))) continue;
    return { verdict: 'deny', message: `This command runs a whole heavy test suite locally${because(rule)}. Run only the cases related to the change with a filter, and leave the full suite to CI.` };
  }
  for (const rule of budget.require || []) {
    if (matches(rule.match, command) && !matches(rule.with, command)) {
      return { verdict: 'deny', message: `This command is missing the required part \`${rule.with}\`${because(rule)}.` };
    }
  }
  return null;
}

function commandDir(command, base) {
  const cd = /(?:^|&&|;|\n)\s*cd\s+("[^"]+"|'[^']+'|[^\s;&|]+)/.exec(command);
  if (!cd) return base;
  return path.resolve(base, cd[1].replace(/^["']|["']$/g, ''));
}

function loadRuns(file) {
  try {
    return JSON.parse(readText(file) || '{}');
  } catch {
    return {};
  }
}

export function checkTestBudget(flow, command, base) {
  const budget = flow.profile.testBudget;
  if (!budget?.mode || budget.mode === 'off') return null;
  const dir = commandDir(command, base);
  const root = (fs.existsSync(dir) && gitRoot(dir)) || dir;
  const file = path.join(flow.paths.runs, 'test-budget.json');
  const runs = loadRuns(file);
  const head = headCommit(root);
  const key = (index) => `${root}#${index}`;
  const decision = decideTestBudget(command, budget, {
    onceState: (index) => ({
      clean: git(root, ['status', '--porcelain', '--untracked-files=no']).out.trim() === '',
      ranAtHead: Boolean(head) && (runs[key(index)] || []).includes(head),
      head,
    }),
  });
  if (!decision) return null;
  if (decision.verdict === 'once') {
    if (head) {
      runs[key(decision.index)] = [...(runs[key(decision.index)] || []), head].slice(-HISTORY);
      writeText(file, `${JSON.stringify(runs, null, 2)}\n`);
    }
    return null;
  }
  return { block: budget.mode === 'block', message: decision.message };
}
