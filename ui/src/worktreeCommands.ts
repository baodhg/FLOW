import type { AgentSession, WorktreeCommand } from "./core";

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
  if (state === "running") return "đang chạy";
  if (state === "done") return "xong";
  if (state === "stopped") return "đã dừng";
  if (state === "timed_out") return "quá thời hạn";
  return exit_code === null ? "lỗi, không có mã thoát" : `lỗi, mã thoát ${exit_code}`;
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
