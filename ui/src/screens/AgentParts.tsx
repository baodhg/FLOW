import { useEffect, useState } from "react";
import { providerLabel, runningTime } from "../agentText";
import { hasMoved, trailText } from "../branchTrail";
import type { BranchStatus } from "../core";
import { count, exactTime, shortAge } from "../format";
import { AgentBrandIcon, BranchIcon, CloudIcon, QuestionIcon, StatusIcon } from "../kit";
import type { StatusIconState } from "../kit";
import { isActive } from "./useAgents";
import type { ShownAgent } from "./useAgents";
import "./agent-hooks.css";

const STATES: Record<ShownAgent["state"], { icon: StatusIconState; name: string }> = {
  setup: { icon: "current", name: "Đang chờ setup" },
  running: { icon: "current", name: "Đang chạy" },
  waiting: { icon: "waiting", name: "Đang chờ" },
  done: { icon: "done", name: "Xong lượt, chờ lệnh mới" },
  exited: { icon: "done", name: "Đã xong" },
  stopped: { icon: "idle", name: "Đã dừng" },
  failed: { icon: "failed", name: "Lỗi" },
};

export const stateName = ({ state }: ShownAgent): string => STATES[state].name;
export const AgentState = ({ session }: { session: ShownAgent }) => <span className="ag-state" data-guess={session.source === "guess" || undefined} data-tip={agentTip(session)}><StatusIcon state={STATES[session.state].icon} />{session.question && <span className="ag-ask" aria-label="Agent đang hỏi"><QuestionIcon /></span>}</span>;

export const AgentFace = ({ session }: { session: ShownAgent }) => (
  <>
    <AgentState session={session} />
    <AgentBrandIcon family={session.family} />
  </>
);

const isCloud = (provider: string) => !providerLabel(provider).startsWith("Chạy");

export function agentTip(session: ShownAgent): string {
  return [STATES[session.state].name, session.question, session.source_reason, session.invalid_hook_lines ? `${session.invalid_hook_lines} dòng trạng thái hook bị lỗi` : undefined, session.state === "failed" && (session.error ?? `Mã thoát ${session.exit_code}`), providerLabel(session.provider)].filter(Boolean).join("\n");
}

export function AgentCloud({ session }: { session: ShownAgent }) {
  if (!isCloud(session.provider)) return null;
  return (
    <span className="ag-cloud" aria-hidden="true">
      <CloudIcon />
    </span>
  );
}

export function AgentAge({ session }: { session: ShownAgent }) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(timer);
  }, []);
  const at = isActive(session) ? session.started_at : session.started_at + session.running_seconds * 1000;
  return (
    <time className="ws-time" data-tip={`${isActive(session) ? "Bắt đầu" : "Kết thúc"} ${exactTime(at)}`}>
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
      {unrecognized > 0 && <em data-tip={`${count(unrecognized)} mục reflog chưa nhận ra`}>{count(unrecognized)} chưa rõ</em>}
      {status?.error && <em data-tip={[status.error.message, ...status.error.causes].join("\n")}>Chưa đọc được</em>}
    </span>
  );
}
