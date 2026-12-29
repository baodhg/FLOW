import { updateAgentHook, useAgentHooks } from "../agentHooks";
import { AgentBrandIcon, Button, PlusIcon } from "../kit";
import { t } from "../language";
import { trackingOf } from "../sessionDiff";
import type { DiffSource } from "../sessionDiff";
import { sessionNumber } from "../format";

export function AgentTracking({ source, onNewAgent }: { source: DiffSource; onNewAgent: (worktree: string) => void }) {
  const isClaude = !source.isTracked && trackingOf(source, []) !== "unsupported";
  const { items, problem } = useAgentHooks({ isWanted: isClaude });
  const tracking = trackingOf(source, items);
  const hook = items?.find(({ agent }) => agent === "claude");
  const error = isClaude ? problem ?? hook?.error : undefined;
  if (!tracking && !error) return null;
  const agent = `${source.name} ${sessionNumber(source.id)}`;
  const text = tracking === "unsupported" ? t("agentDoesNotReportEdits", { agent: source.name })
    : tracking === "new_session" ? t("hookAppliesToNewSessions") : t("editsOfAgentAreNotTracked", { agent });
  return (
    <div className="ws-tracking" role="status">
      <AgentBrandIcon family={source.peers.find(({ id }) => id === source.id)?.family} size={15} />
      <span>{text}</span>
      {tracking === "install" && <Button icon={<PlusIcon />} data-tip={hook?.paths.join("\n")} onClick={() => void updateAgentHook("claude", true)}>{t("installHook")}</Button>}
      {tracking === "new_session" && <Button icon={<PlusIcon />} onClick={() => onNewAgent(source.worktree)}>{t("newAgentSession")}</Button>}
      {error && <p role="alert">{error}</p>}
    </div>
  );
}
