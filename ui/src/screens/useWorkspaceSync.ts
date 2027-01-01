import { useEffect, useRef, useState } from "react";
import { worktreeRevision } from "../agentWorkflow";
import { failureReason, listTerminals } from "../core";
import type { AgentSession, WorktreeList } from "../core";
import { commandPlaces } from "../worktreeCommands";
import { withAgents, withPast, withRunning } from "../workspaceState";
import type { Agents } from "./useAgents";
import type { Answer } from "./useReview";
import { useStable } from "./useStable";
import type { ChangeWorkspace } from "./useTerminals";
import type { WorktreeLookup } from "./worktreeLookup";
import { worktreeId } from "./worktrees";

interface SyncInput {
  root: string | undefined;
  agents: Agents;
  list: Answer<WorktreeList>;
  trees: WorktreeLookup;
  past: ReadonlyMap<string, string>;
  update: ChangeWorkspace;
  onFailure: (reason: string) => void;
}

function useChanged(signature: string, onChange: () => void) {
  const last = useRef(signature);
  useEffect(() => {
    if (last.current === signature) return;
    last.current = signature;
    onChange();
  }, [signature]);
}

export function useWorkspaceSync({ root, agents, list, trees, past, update, onFailure }: SyncInput) {
  const [fileTurn, setFileTurn] = useState(0);
  const readFiles = () => setFileTurn((turn) => turn + 1);
  const refresh = useStable(() => {
    list.reload();
    readFiles();
  });
  useChanged((agents.sessions ?? []).map(({ id, state }) => `${id}:${state}`).join(), refresh);
  useChanged(agents.branches.map((status) => worktreeRevision(status)).join(), readFiles);
  useEffect(() => {
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, []);
  useEffect(() => {
    if (root === undefined) return;
    let isCurrent = true;
    void listTerminals().then(
      (running) => isCurrent && update((current) => withRunning(current, running)),
      (reason: unknown) => isCurrent && onFailure(failureReason(reason)),
    );
    return () => { isCurrent = false; };
  }, [root]);
  useEffect(() => update((current) => withPast(current, new Set(past.keys()))), [root]);
  useEffect(() => {
    if (!agents.sessions || !list.data || root === undefined) return;
    const placesOf = (session: AgentSession) => [trees.idOf(session), worktreeId(root, session.worktree)];
    const places = new Map(agents.sessions.map((session) => [session.id, placesOf(session)]));
    update((current) => withAgents(current, places, commandPlaces(agents.sessions!, placesOf)));
  }, [agents.sessions, list.data, root]);
  return { fileTurn, refresh };
}
