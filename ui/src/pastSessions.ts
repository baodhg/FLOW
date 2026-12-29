import type { AgentSession, ConfiguredAgent, PastSession, PastSessionPage, SkippedTranscript } from "./core.ts";
import { isActive } from "./activity.ts";
import { fold } from "./kit/fold.ts";
import { labels, t } from "./language.ts";

export interface DayGroup {
  title: string;
  sessions: PastSession[];
}

const SKIP_LABELS: Record<SkippedTranscript["reason"], string> = labels({ damaged: "brokenFile", too_large: "tooLargePastSessions", unknown_format: "unknownFormat", unreadable: "unreadable" });
export const skipLabel = (reason: SkippedTranscript["reason"]): string => SKIP_LABELS[reason];

function dayStart(now: number, back = 0): number {
  const date = new Date(now);
  return new Date(date.getFullYear(), date.getMonth(), date.getDate() - back).getTime();
}

export function groupByDay(sessions: PastSession[], now: number): DayGroup[] {
  const today = dayStart(now);
  const yesterday = dayStart(now, 1);
  const sorted = sessions.toSorted((one, other) => other.last_active_at - one.last_active_at);
  return [
    { title: t("today"), sessions: sorted.filter(({ last_active_at: at }) => at >= today) },
    { title: t("yesterday"), sessions: sorted.filter(({ last_active_at: at }) => at >= yesterday && at < today) },
    { title: t("earlier"), sessions: sorted.filter(({ last_active_at: at }) => at < yesterday) },
  ].filter((group) => group.sessions.length > 0);
}

export function resumeBlock(session: PastSession, agents: ConfiguredAgent[] | undefined): string | undefined {
  if (!session.folder_exists) return t("folderNoLongerExists");
  if (session.worktree === null) return t("notInsideAGitWorktree");
  if (!agents) return t("cannotReadAgents");
  const agent = agents.find(({ name }) => name === session.agent);
  if (!agent?.program_found) return t("agentNotFound", { agent: session.agent });
  return agent.enabled ? undefined : t("agentIsDisabled", { agent: session.agent });
}

export function runningCopy<T extends AgentSession>(past: PastSession, sessions: T[]): T | undefined {
  return sessions.find((session) => session.family === past.agent && (session.agent_session_id ?? session.resumed_from) === past.id && isActive(session));
}

export function skippedTotals(skipped: SkippedTranscript[]): { label: string; total: number }[] {
  return (Object.keys(SKIP_LABELS) as SkippedTranscript["reason"][])
    .map((reason) => ({ label: SKIP_LABELS[reason], total: skipped.filter((item) => item.reason === reason).length }))
    .filter(({ total }) => total > 0);
}

export const titleOf = ({ title }: PastSession): string => title || t("untitledSession");

export const folderName = (path: string): string => path.split("/").at(-1) || path;

export interface TextPart {
  text: string;
  isMatch: boolean;
}

export function markParts(text: string, query: string): TextPart[] {
  const wanted = fold(query.trim());
  if (wanted === "") return [{ text, isMatch: false }];
  const letters = [...text.normalize("NFC")];
  const folded = letters.map(fold);
  const owners = folded.flatMap((piece, index) => Array.from(piece, () => index));
  const whole = folded.join("");
  const parts: TextPart[] = [];
  let shown = 0;
  for (let at = whole.indexOf(wanted); at >= 0; at = whole.indexOf(wanted, at + wanted.length)) {
    const start = owners[at]!;
    const end = owners[at + wanted.length - 1]! + 1;
    if (start > shown) parts.push({ text: letters.slice(shown, start).join(""), isMatch: false });
    parts.push({ text: letters.slice(start, end).join(""), isMatch: true });
    shown = end;
  }
  if (shown < letters.length) parts.push({ text: letters.slice(shown).join(""), isMatch: false });
  return parts;
}

export function withEarlier(shown: PastSessionPage, earlier: PastSessionPage): PastSessionPage {
  return { ...shown, turns: [...earlier.turns, ...shown.turns], earlier_turns: earlier.earlier_turns };
}
