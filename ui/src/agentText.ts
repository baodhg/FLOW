import type { AgentSession, RecoveryAdvice } from "./core";
import { t } from "./language.ts";

const LOCAL = ["local", "tại máy"];
export const pathProblem = () => t("cannotReadTheLoginShellPath");
const PASTE_START = "\x1b[200~";
const PASTE_END = "\x1b[201~";

export function runningTime(seconds: number): string {
  const two = (value: number) => String(value).padStart(2, "0");
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  return hours > 0 ? `${hours}:${two(minutes % 60)}:${two(seconds % 60)}` : `${minutes}:${two(seconds % 60)}`;
}

export const isCloudProvider = (provider: string): boolean => !LOCAL.includes(provider.trim().toLocaleLowerCase("vi"));

export const providerLabel = (provider: string): string => (isCloudProvider(provider) ? t("sendsCodeToProvider", { provider }) : t("runsOnThisMachine"));

type Selected = Pick<AgentSession, "selection" | "selection_error">;

export const sessionModel = ({ selection }: Selected): string | undefined => [selection?.model, selection?.effort].filter(Boolean).join(" · ") || undefined;

const MODEL_TEXT = { in_use: "modelInUse", last_read: "modelLastRead", requested: "modelRequestedAtLaunch" } as const;
const EFFORT_TEXT = { in_use: "effortInUse", last_read: "effortLastRead", requested: "effortRequestedAtLaunch" } as const;

function originText(session: Selected): string[] {
  const { selection } = session;
  if (!selection) return [];
  const { model, effort, model_origin, effort_origin } = selection;
  if (model && (!effort || model_origin === effort_origin)) return [t(MODEL_TEXT[model_origin], { model: sessionModel(session) ?? model })];
  return [model && t(MODEL_TEXT[model_origin], { model }), effort && t(EFFORT_TEXT[effort_origin], { effort })].filter((line): line is string => Boolean(line));
}

export function isModelInUse({ selection }: Selected): boolean {
  if (!selection) return false;
  return (!selection.model || selection.model_origin === "in_use") && (!selection.effort || selection.effort_origin === "in_use");
}

export function sessionModelTip(session: Selected): string | undefined {
  const problem = session.selection_error && t("cannotReadTheLatestModel", { reason: session.selection_error });
  return [...originText(session), problem].filter(Boolean).join("\n") || undefined;
}

const ENDED: AgentSession["state"][] = ["exited", "stopped", "failed"];

export const sessionHostLimit = ({ state, refuses_replaced_desk }: Pick<AgentSession, "state" | "refuses_replaced_desk">): string | undefined =>
  refuses_replaced_desk === false && !ENDED.includes(state) ? t("olderSessionHost") : undefined;

export const agentNote = ({ program_found }: { program_found: boolean }): string | undefined => (program_found ? undefined : t("programNotFoundInPath"));

export function agentName(agent: string, taken: string[]): string {
  const stem = agent.replace(/[^A-Za-z0-9_-]+/g, "-").replace(/^-+|-+$/g, "") || "agent";
  const used = new Set(taken.map((name) => name.split("/").at(-1)));
  let number = 1;
  while (used.has(`${stem}-${number}`)) number += 1;
  return `${stem}-${number}`;
}

export const takenBranch = (message: string): string | undefined => /^branch (\S+) already exists$/.exec(message)?.[1];

export function pastedText(text: string): string {
  const plain = text.replace(/\r\n?/g, "\n").replace(/[^\P{Cc}\n\t]/gu, "");
  return `${PASTE_START}${plain}${PASTE_END}`;
}

export function launchAdvice(code: string, recovery: RecoveryAdvice | undefined, failedAt: number, now: number) {
  if (!recovery) return;
  const temporary = code === "model_loading" || code === "model_unreachable";
  const delay = recovery.retry_delays_seconds[0];
  const retry = temporary && recovery.action === "retry_launch" && delay !== undefined && Number.isSafeInteger(delay) && delay >= 0;
  const seconds = retry ? Math.max(0, Math.ceil((failedAt + delay * 1000 - now) / 1000)) : undefined;
  const inspect = recovery.action === "inspect_session" || recovery.action === "review_failure";
  const title = inspect ? t("checkTheSessionBeforeContinuing")
    : !temporary ? t("checkTheAgentConfiguration")
    : !retry ? t("outOfAttempts")
    : code === "model_loading" ? t("modelIsLoading") : t("cannotConnectToTheModel");
  return { title, seconds, confirm: recovery.requires_confirmation, changeModel: temporary && !inspect };
}

export function codeFence(content: string): string {
  let longest = 2;
  let run = 0;
  for (const char of content) {
    run = char === "`" ? run + 1 : 0;
    if (run > longest) longest = run;
  }
  return "`".repeat(longest + 1);
}
