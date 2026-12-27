import type { UsageQuota, UsageReport, UsageRow, UsageSource } from "../../src/agentUsage";

type Handler = (input: Record<string, unknown>) => unknown;

const HOUR = 3_600_000;
const MINUTE = 60_000;
const RHYTHM = [2, 1, 0, 0, 0, 0, 0, 1, 5, 14, 24, 19, 7, 11, 21, 26, 22, 14, 6, 8, 17, 23, 15, 6];
const WORK: { agent: string; model: string; repo: string | null; branch: string | null; folder: string | null; session: string; weight: number }[] = [
  { agent: "claude", model: "opus-5.6", repo: "flow", branch: "feat/proto-inbox", folder: null, session: "c-71", weight: 5 },
  { agent: "codex", model: "gpt-6.2-sol", repo: "flow", branch: "feat/ask", folder: null, session: "x-14", weight: 6 },
  { agent: "claude", model: "sonnet-5.6", repo: "flow", branch: "main", folder: null, session: "c-68", weight: 2 },
  { agent: "codex", model: "gpt-6-luna", repo: "flow", branch: "feat/model-probe", folder: null, session: "x-11", weight: 2 },
  { agent: "claude", model: "opus-5.6", repo: "CastrolMobility", branch: "feat/login", folder: null, session: "c-59", weight: 3 },
  { agent: "claude", model: "haiku-5.5", repo: "CastrolMobility", branch: "main", folder: null, session: "c-44", weight: 1 },
  { agent: "codex", model: "gpt-6.2-sol", repo: null, branch: null, folder: "landing", session: "x-09", weight: 1 },
];

function randomFrom(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state * 1_664_525 + 1_013_904_223) >>> 0;
    return state / 2 ** 32;
  };
}

function sampleRows(now: number): UsageRow[] {
  const random = randomFrom(20261225);
  const rows: UsageRow[] = [];
  for (let day = 60; day >= 0; day -= 1) {
    const midnight = new Date(now);
    midnight.setHours(0, 0, 0, 0);
    midnight.setDate(midnight.getDate() - day);
    const isWeekend = [0, 6].includes(midnight.getDay());
    const mood = (0.55 + random() * 0.75) * (isWeekend ? 0.4 : 1);
    RHYTHM.forEach((level, hour) => {
      for (const { weight, ...place } of WORK) {
        const luck = random();
        const isBusy = luck < 0.2 + weight * 0.1;
        const at = new Date(midnight).setHours(hour, Math.floor(random() * 60));
        if (!isBusy || level === 0 || at > now) continue;
        const size = level * weight * mood * (0.4 + random()) * 1_050;
        const isClaude = place.agent === "claude";
        const output = Math.round(size * 0.24);
        rows.push({
          ...place,
          at,
          fresh: Math.round(size * (isClaude ? 0.16 : 0.76)),
          cache_write: isClaude ? Math.round(size * 0.6) : null,
          cache_read: Math.round(size * (9 + random() * 8)),
          output,
          thinking: Math.round(output * 0.38),
        });
      }
    });
  }
  return rows;
}

let sources: UsageSource[] = [
  { agent: "claude", provider: "Anthropic", path: "~/.claude/projects", enabled: true, files: 214, duplicates: 0, older_files: 96, unread_lines: 0, skipped: [] },
  { agent: "codex", provider: "OpenAI", path: "~/.codex/sessions", enabled: true, files: 1_502, duplicates: 6_008, older_files: 410, unread_lines: 3, skipped: [{ path: "~/.codex/sessions/2026/12/02/rollout-9f.jsonl", reason: "too_large", detail: "larger than 512 MB" }] },
];
let sample: UsageRow[] | undefined;

function report(): UsageReport {
  const now = Date.now();
  sample ??= sampleRows(now);
  const enabled = new Set(sources.filter((source) => source.enabled).map(({ agent }) => agent));
  const quotas: UsageQuota[] = [
    { agent: "codex", scope: "codex", plan: "team", window_minutes: 300, used_percent: 62, resets_at: now + 1.4 * HOUR, seen_at: now - 3 * MINUTE },
    { agent: "codex", scope: "codex", plan: "team", window_minutes: 10_080, used_percent: 38, resets_at: now + 76 * HOUR, seen_at: now - 3 * MINUTE },
  ];
  return { read_at: now, rows: sample.filter(({ agent }) => enabled.has(agent)), sources, quotas: quotas.filter(({ agent }) => enabled.has(agent)) };
}

export const handlers: Record<string, Handler> = {
  read_agent_usage: report,
  set_usage_source: ({ agent, enabled }) => {
    sources = sources.map((source) => (source.agent === agent ? { ...source, enabled: Boolean(enabled) } : source));
    return report();
  },
};
