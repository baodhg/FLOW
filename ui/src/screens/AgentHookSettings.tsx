import { updateAgentHook, useAgentHooks } from "../agentHooks";
import type { AgentHookStatus } from "../core";
import { AgentBrandIcon, SettingRow, Switch } from "../kit";
import { t } from "../language";
import "./agent-hooks.css";

const NAMES: Record<AgentHookStatus["agent"], string> = { claude: "Claude Code", codex: "Codex" };

export function AgentHookSettings() {
  const { items = [], problem } = useAgentHooks({ checksVersions: true });
  return <div className="fl-setting-group" aria-label={t("statusHooks")}>
    <h3>{t("statusHooks")}</h3>
    {problem && <p className="fl-setting-error" role="alert">{problem}</p>}
    {items.map((item) => <SettingRow key={item.agent} icon={<AgentBrandIcon family={item.agent} />} label={NAMES[item.agent]} labelId={`ah-${item.agent}`} detail={[...item.paths, item.limitation].filter(Boolean).join("\n")} error={item.error ?? undefined}>
      <Switch labelledBy={`ah-${item.agent}`} checked={item.status === "installed"} disabled={item.status === "error"} onChange={(on) => void updateAgentHook(item.agent, on)} />
    </SettingRow>)}
  </div>;
}
