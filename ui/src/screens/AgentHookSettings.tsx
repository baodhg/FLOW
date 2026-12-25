import { useEffect, useState } from "react";
import { listAgentHooks, setAgentHook } from "../core";
import type { AgentHookStatus } from "../core";
import { AgentBrandIcon, SettingRow, Switch } from "../kit";
import "./agent-hooks.css";

const hookNames = { claude: "Claude Code", codex: "Codex" } as const;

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
  return <div className="fl-setting-group" aria-label="Hooks trạng thái">
    <h3>Hooks trạng thái</h3>
    {problem && <p className="fl-setting-error" role="alert">{problem}</p>}
    {items.map((item) => <SettingRow key={item.agent} icon={<AgentBrandIcon family={item.agent} />} label={hookNames[item.agent]} labelId={`ah-${item.agent}`} detail={item.agent === "claude" ? "~/.claude/settings.json" : "~/.codex/hooks.json"} error={item.error ?? undefined}>
      <Switch labelledBy={`ah-${item.agent}`} checked={item.status === "installed"} disabled={item.status === "error"} onChange={(on) => void update(item.agent, on)} />
    </SettingRow>)}
  </div>;
}
