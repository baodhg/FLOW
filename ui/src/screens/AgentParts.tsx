import { useEffect, useState } from "react";
import { runningTime } from "../agentText";
import { BranchIcon, StatusIcon } from "../kit";
import type { StatusIconState } from "../kit";
import { isActive } from "./useAgents";
import type { ShownAgent } from "./useAgents";

const STATES: Record<ShownAgent["state"], { icon: StatusIconState; name: string }> = {
  running: { icon: "current", name: "Đang chạy" },
  waiting: { icon: "waiting", name: "Đang chờ" },
  exited: { icon: "done", name: "Đã xong" },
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

export function BranchTrail({ branches }: { branches: string[] }) {
  return (
    <span className="ws-trail" data-moved={branches.length > 1 || undefined} data-tip={branches.length > 1 ? `Đã đổi nhánh: ${branches.join(" → ")}` : undefined}>
      <BranchIcon />
      <bdi data-tip-overflow={branches.length > 1 ? undefined : ""}>{branches.join(" → ")}</bdi>
    </span>
  );
}
