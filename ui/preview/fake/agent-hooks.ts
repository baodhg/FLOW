import type { AgentHookStatus } from "../../src/core";

export const fakeAgentHooks: AgentHookStatus[] = [
  { agent: "claude", status: "installed", error: null, paths: ["~/.claude/settings.json", "~/work/claude/settings.json"], limitation: null },
  { agent: "codex", status: "missing", error: null, paths: ["~/.codex/hooks.json"], limitation: null },
];
