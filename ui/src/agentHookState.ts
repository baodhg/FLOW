import type { AgentSession } from "./core";
import { t } from "./language.ts";

export function sourceForSession(session: AgentSession) {
  if (session.has_started === false || ["setup", "stopped", "exited", "failed"].includes(session.state)) {
    return { source: undefined, source_reason: null, question: null, turn_error: null };
  }
  const reason = session.source_reason === "no_hook"
    ? t("hookNotInstalledStatusIsGuessed")
    : session.source_reason === "hook_unreadable"
      ? t("cannotReadHookStatusError", { error: session.source_error ?? "unknown error" })
      : null;
  return {
    source: session.source ?? "guess" as const,
    source_reason: session.source === "hook" ? null : reason ?? t("hookNotInstalledStatusIsGuessed"),
    question: session.question ?? null,
    turn_error: session.turn_error ?? null,
  };
}
