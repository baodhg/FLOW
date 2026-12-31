import { useEffect, useState } from "react";
import type { ButtonHTMLAttributes } from "react";
import { sessionHostLimit, isCloudProvider, isModelInUse, providerLabel, runningTime, sessionModel, sessionModelTip } from "../agentText";
import { hasMoved, trailText } from "../branchTrail";
import type { AgentFamily, BranchStatus } from "../core";
import { count, exactTime, shortAge } from "../format";
import { AgentBrandIcon, BranchIcon, CheckIcon, CloudIcon, DiffIcon, IconButton, MachineIcon, QuestionIcon, StatusIcon } from "../kit";
import type { StatusIconState } from "../kit";
import { isActive } from "./useAgents";
import type { ShownAgent } from "./useAgents";
import { t } from "../language";
import "./agent-hooks.css";

const STATES: Record<ShownAgent["state"], { icon: StatusIconState; name: string }> = {
  setup: { icon: "current", get name() { return t("waitingForSetup"); } },
  running: { icon: "current", get name() { return t("running"); } },
  waiting: { icon: "waiting", get name() { return t("waiting"); } },
  done: { icon: "done", get name() { return t("turnFinishedWaitingForInput"); } },
  interrupted: { icon: "idle", get name() { return t("turnInterruptedWaitingForInput"); } },
  exited: { icon: "done", get name() { return t("done"); } },
  stopped: { icon: "idle", get name() { return t("stopped"); } },
  failed: { icon: "failed", get name() { return t("error"); } },
};

export const stateName = ({ state }: ShownAgent): string => STATES[state].name;
export const AgentState = ({ session }: { session: ShownAgent }) => <span className="ag-state" data-guess={session.source === "guess" || undefined} data-tip={agentTip(session)}><StatusIcon state={STATES[session.state].icon} />{session.question && <span className="ag-ask" aria-label={t("agentIsAsking")}><QuestionIcon /></span>}</span>;

export const AgentFace = ({ session }: { session: ShownAgent }) => (
  <>
    <AgentState session={session} />
    <AgentBrandIcon family={session.family} />
  </>
);

export function agentTip(session: ShownAgent): string {
  return [STATES[session.state].name, sessionModelTip(session), session.question, session.turn_error, session.source_reason, sessionHostLimit(session), session.invalid_hook_lines ? t("countHookLinesAreBrokenOr", { count: session.invalid_hook_lines }) : undefined, session.state === "failed" && (session.error ?? t("exitCodeCode", { code: session.exit_code! })), providerLabel(session.provider)].filter(Boolean).join("\n");
}

export function ProviderMark({ provider }: { provider: string }) {
  const label = providerLabel(provider);
  const cloud = isCloudProvider(provider);
  return (
    <span className="ag-provider" role="img" aria-label={label} data-tip={label} data-cloud={cloud || undefined}>
      {cloud ? <CloudIcon /> : <MachineIcon />}
    </span>
  );
}

export function SessionModel({ session }: { session: ShownAgent }) {
  const tip = sessionModelTip(session);
  if (!tip) return null;
  return (
    <span className="ag-model" data-tip={tip} data-requested={!isModelInUse(session) || undefined}>
      <bdi>{sessionModel(session)}</bdi>
      {session.selection_error && <StatusIcon state="failed" />}
    </span>
  );
}

interface AgentChoiceProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  family: AgentFamily | null;
  name: string;
  provider: string | undefined;
  detail?: string;
  isPicked: boolean;
}

export function AgentChoice({ family, name, provider, detail, isPicked, ...rest }: AgentChoiceProps) {
  return (
    <button type="button" role="radio" aria-checked={isPicked} {...rest}>
      <AgentBrandIcon family={family} />
      <span>
        <b>
          {name}
          {provider !== undefined && <ProviderMark provider={provider} />}
        </b>
        {detail && <small>{detail}</small>}
      </span>
      {isPicked && <CheckIcon />}
    </button>
  );
}

export const ReviewMark = ({ reason, onOpen }: { reason: string; onOpen: () => void }) => (
  <IconButton className="aw-review-mark" label={t("changesNeedReview")} data-tip={t("changesNeedReviewReason", { reason })} onClick={onOpen}>
    <DiffIcon />
  </IconButton>
);

export function AgentAge({ session }: { session: ShownAgent }) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(timer);
  }, []);
  const at = isActive(session) ? session.started_at : session.started_at + session.running_seconds * 1000;
  return (
    <time className="ws-time" data-tip={`${isActive(session) ? t("start") : t("end")} ${exactTime(at)}`}>
      {shortAge(at, now)}
    </time>
  );
}

export function AgentTime({ session }: { session: ShownAgent }) {
  const [, tick] = useState(0);
  const isRunning = isActive(session);
  useEffect(() => {
    if (!isRunning) return;
    const timer = window.setInterval(() => tick((turn) => turn + 1), 1000);
    return () => window.clearInterval(timer);
  }, [isRunning]);
  const seconds = isRunning ? Math.max(0, Math.floor((Date.now() - session.started_at) / 1000)) : session.running_seconds;
  return <time className="ws-time">{runningTime(seconds)}</time>;
}

interface BranchTrailProps {
  status: BranchStatus | undefined;
  branch: string;
  shorten?: (branch: string) => string;
}

export function BranchTrail({ status, branch, shorten }: BranchTrailProps) {
  const text = (status && trailText(status, shorten)) || branch;
  const isMoved = status !== undefined && hasMoved(status);
  const unrecognized = status?.trail?.unrecognized_entries ?? 0;
  if (!text && !status?.error) return null;
  return (
    <span className="ws-trail" data-moved={isMoved || undefined} data-tip={isMoved ? trailText(status) : undefined}>
      <BranchIcon />
      <bdi data-tip-overflow={isMoved ? undefined : ""}>{text}</bdi>
      {unrecognized > 0 && <em data-tip={t("countUnrecognizedReflogEntries", { count: count(unrecognized) })}>{t("countUnknown", { count: count(unrecognized) })}</em>}
      {status?.error && <em data-tip={[status.error.message, ...status.error.causes].join("\n")}>{t("cannotRead")}</em>}
    </span>
  );
}
