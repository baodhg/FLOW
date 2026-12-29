import { useEffect, useState } from "react";
import { listAgentHooks, setAgentHook } from "../core";
import type { AgentHookStatus } from "../core";
import { AgentBrandIcon, SettingRow, Switch } from "../kit";
import { t } from "../language";
import "./agent-hooks.css";

const hooks = {
  claude: { name: "Claude Code", path: "~/.claude/settings.json" },
  codex: { name: "Codex", path: "~/.codex/hooks.json" },
} satisfies Record<AgentHookStatus["agent"], { name: string; path: string }>;

export function AgentHookSettings() {
  const [items, setItems] = useState<AgentHookStatus[]>([]);
  const [problem, setProblem] = useState<string>();
  useEffect(() => {
    void listAgentHooks().then(setItems).catch((error: unknown) => setProblem(String(error)));
  }, []);
  const update = async (agent: AgentHookStatus["agent"], installed: boolean) => {
    try { setItems(await setAgentHook(agent, installed)); setProblem(undefined); }
    catch (error) { setProblem(String(error)); }
  };
  return <div className="fl-setting-group" aria-label={t("statusHooks")}>
    <h3>{t("statusHooks")}</h3>
    {problem && <p className="fl-setting-error" role="alert">{problem}</p>}
    {items.map((item) => <SettingRow key={item.agent} icon={<AgentBrandIcon family={item.agent} />} label={hooks[item.agent].name} labelId={`ah-${item.agent}`} detail={hooks[item.agent].path} error={item.error ?? undefined}>
      <Switch labelledBy={`ah-${item.agent}`} checked={item.status === "installed"} disabled={item.status === "error"} onChange={(on) => void update(item.agent, on)} />
    </SettingRow>)}
  </div>;
}
