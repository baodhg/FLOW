import type { CommitAgents } from "../core";
import { t } from "../language";
import type { Peer } from "../sessionDiff";
import { Agents } from "./Agents";

export function Credit({ found, agents, isShort, isAlwaysShown }: { found: CommitAgents | undefined; agents: Peer[]; isShort?: boolean; isAlwaysShown?: boolean }) {
  if (!found && !isAlwaysShown) return null;
  const tip = found && !found.is_read ? t("diffTooLargeToMatchAgents") : t("agentUnknown");
  return <span className="hd-agents">{found?.is_read ? <Agents ids={found.agents} agents={agents} isShort={isShort} /> : <span role="img" aria-label={t("agentUnknown")} data-tip={tip}>?</span>}</span>;
}
