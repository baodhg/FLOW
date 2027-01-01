import { useState } from "react";
import { createRequestSender } from "../agentWorkflow";
import type { AgentRequest } from "../agentWorkflow";
import { listAgentSessions, listConfiguredAgents, pasteTerminal, readHandoff, writeTerminal } from "../core";
import type { AgentSession } from "../core";
import { verifyHandoff } from "../handoff";

export function useAgentRequest(root: string | undefined, onSession: (session: AgentSession) => void) {
  const [request, setRequest] = useState<{ root: string; draft: AgentRequest }>();
  const [send] = useState(() => createRequestSender(listAgentSessions, pasteTerminal, writeTerminal));
  const draft = request && request.root === root ? request.draft : undefined;

  const deliver = async (session: AgentSession, text: string) => {
    if (!draft) throw new Error("Workspace changed");
    const { handoff } = draft;
    if (handoff) {
      const [live, installed, current] = await Promise.all([listAgentSessions(), listConfiguredAgents(), readHandoff(handoff.treeId, handoff.snapshot.document.task.id)]);
      verifyHandoff(draft, session, current, live, installed.agents);
    }
    const result = await send(session, text);
    if (!handoff || result === "manual") onSession(session);
    return result;
  };
  return {
    draft,
    deliver,
    compose: (next: AgentRequest) => root !== undefined && setRequest({ root, draft: next }),
    close: () => setRequest(undefined),
  };
}
