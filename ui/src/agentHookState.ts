import type { AgentSession } from "./core";

export function sourceForSession(session: AgentSession) {
  if (session.has_started === false || ["setup", "stopped", "exited", "failed"].includes(session.state)) {
    return { source: undefined, source_reason: null, question: null };
  }
  const reason = session.source_reason === "no_hook"
    ? "Chưa cài hook, trạng thái được đoán theo terminal"
    : session.source_reason === "hook_unreadable"
      ? `Không đọc được trạng thái hook: ${session.source_error ?? "unknown error"}`
      : null;
  return {
    source: session.source ?? "guess" as const,
    source_reason: session.source === "hook" ? null : reason ?? "Chưa cài hook, trạng thái được đoán theo terminal",
    question: session.question ?? null,
  };
}
