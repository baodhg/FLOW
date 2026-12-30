import { useCallback, useEffect, useRef, useState } from "react";
import { chooseWorktreeDirectory, listAgentSessions, listConfiguredAgents, refreshAgentModels, saveAgentLaunch, setAgentEnabled, toFailure, watchBranches, worktreeDirectory } from "../core";
import type { AgentChange, AgentList, AgentSession, BranchStatus, Failure } from "../core";
import { commandsOf, isSameSession } from "../worktreeCommands";
import { TerminalSession, agentConnection } from "./terminalSession";
import { accountExpiry, expireAccount } from "../agentArguments";
import { sourceForSession } from "../agentHookState";
import { oneAtATime, pageClock } from "../polling";

const POLL_MS = 1000;
const LATE_MS = 5000;

export interface ShownAgent extends AgentSession {
  started_at: number;
  source: "hook" | "guess" | undefined;
  source_reason: string | null;
  question: string | null;
}

export { isActive, takesInput } from "../activity";

export function useAgents(theme: string, fontSize: number) {
  const [sessions, setSessions] = useState<ShownAgent[]>();
  const [agents, setAgents] = useState<AgentList>();
  const [branches, setBranches] = useState<BranchStatus[]>([]);
  const [directory, setDirectory] = useState<string | null>(null);
  const [failure, setFailure] = useState<Failure>();
  const [listFailure, setListFailure] = useState<Failure>();
  const [isLate, setLate] = useState(false);
  const terminals = useRef(new Map<number, TerminalSession>());

  useEffect(() => {
    if (!agents) return;
    const expires = Math.min(...agents.agents.map(accountExpiry));
    if (!Number.isFinite(expires)) return;
    const timer = window.setTimeout(() => {
      const now = Date.now();
      setAgents((current) => current === agents ? { ...agents, agents: agents.agents.map((agent) => expireAccount(agent, now)) } : current);
    }, Math.max(0, expires - Date.now()));
    return () => window.clearTimeout(timer);
  }, [agents]);

  const read = useCallback(async () => {
    try {
      const listed = (await listAgentSessions()).map((session) => ({ ...session, ...sourceForSession(session) }));
      setSessions((shown) => {
        if (shown?.length === listed.length && listed.every((session, index) => isSameSession(shown[index]!, session))) return shown;
        const now = Date.now();
        return listed.map((session) => ({ ...session, started_at: shown?.find(({ id }) => id === session.id)?.started_at ?? now - session.running_seconds * 1000 }));
      });
      setListFailure(undefined);
    } catch (reason) {
      setListFailure(toFailure(reason));
    }
  }, []);
  const [{ poll, refresh }] = useState(() => oneAtATime({ clock: pageClock, read, lateAfter: LATE_MS, onLate: setLate }));

  const attempt = useCallback(async (request: () => Promise<void>) => {
    try {
      await request();
      setFailure(undefined);
    } catch (reason) {
      setFailure(toFailure(reason));
    }
  }, []);

  useEffect(() => {
    void attempt(async () => {
      setDirectory(await worktreeDirectory());
      await watchBranches(setBranches);
      setAgents(await listConfiguredAgents());
    });
    poll();
    const timer = window.setInterval(() => poll(), POLL_MS);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    if (!sessions) return;
    for (const [id, open] of terminals.current) {
      if (sessions.some((session) => session.id === id || commandsOf(session).some(({ terminal: command }) => command === id))) continue;
      open.dispose();
      terminals.current.delete(id);
    }
  }, [sessions]);

  useEffect(() => {
    for (const open of terminals.current.values()) open.setAppearance(theme, fontSize);
  }, [theme, fontSize]);

  const terminalAt = (id: number, worktree: string) => {
    const open = terminals.current.get(id);
    if (open) return open;
    const started = new TerminalSession({ root: worktree, path: "" }, fontSize, agentConnection(id));
    started.setAppearance(theme, fontSize);
    terminals.current.set(id, started);
    return started;
  };

  return {
    sessions,
    branches,
    agents: agents?.agents,
    permission: agents?.permission,
    pathError: agents?.path_error ?? undefined,
    directory,
    failure: failure ?? listFailure,
    isLate,
    refresh,
    terminal: (session: AgentSession) => terminalAt(session.id, session.worktree),
    commandTerminal: (terminal: number, worktree: string) => terminalAt(terminal, worktree),
    toggle: (name: string, enabled: boolean) => attempt(async () => setAgents(await setAgentEnabled(name, enabled))),
    refreshModels: (name: string) => attempt(async () => setAgents(await refreshAgentModels(name))),
    saveLaunch: async (change: AgentChange) => {
      try {
        setAgents(await saveAgentLaunch(change));
        return undefined;
      } catch (reason) {
        const { message, causes } = toFailure(reason).error;
        return [message, ...causes].join(": ");
      }
    },
    chooseDirectory: () => attempt(async () => setDirectory(await chooseWorktreeDirectory())),
  };
}

export type Agents = ReturnType<typeof useAgents>;
