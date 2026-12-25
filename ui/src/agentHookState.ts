import type { AgentSession } from "./core";

export function sourceForSession(session: AgentSession) {
  return {
    source: session.source ?? "guess" as const,
    source_reason: session.source === "hook" ? session.source_reason ?? null : session.source_reason ?? "Chưa cài hook, đoán theo terminal",
    question: session.question ?? null,
  };
}
