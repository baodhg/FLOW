import type { AgentSession, WorktreeCommand } from "./core";
import { t } from "./language.ts";

export type CommandKind = "setup" | "archive";

export interface NamedCommand extends WorktreeCommand {
  kind: CommandKind;
}

const NAMES: Record<CommandKind, string> = { setup: "Setup", archive: "Archive" };

export const commandName = (kind: CommandKind): string => NAMES[kind];

export const commandsOf = ({ setup, archive }: AgentSession): NamedCommand[] => [
  ...(setup ? [{ kind: "setup" as const, ...setup }] : []),
  ...(archive ? [{ kind: "archive" as const, ...archive }] : []),
];

export function commandText({ state, exit_code }: WorktreeCommand): string {
  if (state === "running") return t("runningWorktreeCommands");
  if (state === "done") return t("doneAskPanel");
  if (state === "stopped") return t("stoppedAskPanel");
  if (state === "timed_out") return t("timedOut");
  return exit_code === null ? t("failedNoExitCode") : t("failedExitCodeCode", { code: exit_code });
}

export function commandPlaces(sessions: AgentSession[], placesOf: (session: AgentSession) => string[]): Map<number, string[]> {
  return new Map(sessions.flatMap((session) => commandsOf(session).map(({ terminal }) => [terminal, placesOf(session)] as const)));
}

export function isSameSession(one: AgentSession, other: AgentSession): boolean {
  const steady = ({ running_seconds: _, health, ...rest }: AgentSession) => {
    if (!health) return { ...rest, health };
    const { quiet_seconds: _quiet, hook_age_seconds: _age, ...state } = health;
    return { ...rest, health: state };
  };
  const before = steady(one);
  return Object.entries(steady(other)).every(([key, value]) => JSON.stringify(before[key as keyof typeof before]) === JSON.stringify(value));
}
