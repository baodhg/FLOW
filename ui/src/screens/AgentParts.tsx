import { useEffect, useState } from "react";
import { runningTime } from "../agentText";
import { hasMoved, trailText } from "../branchTrail";
import type { BranchStatus } from "../core";
import { count } from "../format";
import { BranchIcon, StatusIcon } from "../kit";
import type { StatusIconState } from "../kit";
import { isActive } from "./useAgents";
import type { ShownAgent } from "./useAgents";

const STATES: Record<ShownAgent["state"], { icon: StatusIconState; name: string }> = {
  running: { icon: "current", name: "Đang chạy" },
  waiting: { icon: "waiting", name: "Đang chờ" },
  exited: { icon: "done", name: "Đã xong" },
  stopped: { icon: "idle", name: "Đã dừng" },
  failed: { icon: "failed", name: "Lỗi" },
};

export const stateName = ({ state }: ShownAgent): string => STATES[state].name;
export const AgentState = ({ session }: { session: ShownAgent }) => <StatusIcon state={STATES[session.state].icon} />;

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
  return (
    <span className="ws-trail" data-moved={isMoved || undefined} data-tip={isMoved ? trailText(status) : undefined}>
      <BranchIcon />
      <bdi data-tip-overflow={isMoved ? undefined : ""}>{text}</bdi>
      {unrecognized > 0 && <em data-tip={`${count(unrecognized)} mục reflog chưa nhận ra`}>{count(unrecognized)} chưa rõ</em>}
      {status?.error && <em data-tip={[status.error.message, ...status.error.causes].join("\n")}>Chưa đọc được</em>}
    </span>
  );
}
