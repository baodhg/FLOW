import type { AgentHookStatus } from "../../src/core";

export const fakeAgentHooks: AgentHookStatus[] = [
  { agent: "claude", status: "installed", error: null },
  { agent: "codex", status: "missing", error: null },
];
