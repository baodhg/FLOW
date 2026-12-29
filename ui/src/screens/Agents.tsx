import { AgentBrandIcon } from "../kit";
import type { Peer } from "../sessionDiff";
import { sessionNumber } from "../format";

export function Agents({ ids, agents, isShort }: { ids: number[]; agents: Peer[]; isShort?: boolean }) {
  return ids.map((id) => {
    const agent = agents.find((item) => item.id === id);
    const name = `${agent?.name ?? ""} ${sessionNumber(id)}`.trim();
    return <span key={id} className="sd-agent" role="img" data-tip={isShort ? name : undefined} aria-label={name}><AgentBrandIcon family={agent?.family} size={13} />{isShort ? sessionNumber(id) : name}</span>;
  });
}
