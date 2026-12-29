import { updateAgentHook, useAgentHooks } from "../agentHooks";
import type { AgentHookStatus } from "../core";
import { AgentBrandIcon, SettingRow, Switch } from "../kit";
import { t } from "../language";
import "./agent-hooks.css";

export const HOOKS = {
  claude: { name: "Claude Code", path: "~/.claude/settings.json" },
  codex: { name: "Codex", path: "~/.codex/hooks.json" },
} satisfies Record<AgentHookStatus["agent"], { name: string; path: string }>;

export function AgentHookSettings() {
  const { items = [], problem } = useAgentHooks();
  return <div className="fl-setting-group" aria-label={t("statusHooks")}>
    <h3>{t("statusHooks")}</h3>
    {problem && <p className="fl-setting-error" role="alert">{problem}</p>}
    {items.map((item) => <SettingRow key={item.agent} icon={<AgentBrandIcon family={item.agent} />} label={HOOKS[item.agent].name} labelId={`ah-${item.agent}`} detail={HOOKS[item.agent].path} error={item.error ?? undefined}>
      <Switch labelledBy={`ah-${item.agent}`} checked={item.status === "installed"} disabled={item.status === "error"} onChange={(on) => void updateAgentHook(item.agent, on)} />
    </SettingRow>)}
  </div>;
}
