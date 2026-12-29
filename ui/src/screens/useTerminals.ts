import { useEffect, useRef } from "react";
import { failureLine } from "../terminalText";
import { addTab, closePane, currentTab, renamePane, selectPane, setRatio, splitPane, takeTab } from "../terminalLayout";
import type { SplitDirection, SplitStep, TabSet } from "../terminalLayout";
import { setOf, settled, withPane, withSet } from "../workspaceState";
import type { WorkspaceState } from "../workspaceState";
import { TerminalSession, shellConnection } from "./terminalSession";
import { t } from "../language.ts";

export type ChangeWorkspace = (change: (state: WorkspaceState) => WorkspaceState) => void;

interface TerminalsInput {
  root: string | undefined;
  state: WorkspaceState;
  update: ChangeWorkspace;
  theme: string;
  fontSize: number;
}

const newPane = () => `terminal-${crypto.randomUUID()}`;

export function useTerminals({ root, state, update, theme, fontSize }: TerminalsInput) {
  const sessions = useRef(new Map<string, TerminalSession>());
  const { folders } = state.terminals;

  const session = (pane: string) => {
    const open = sessions.current.get(pane);
    const path = folders[pane];
    if (open || path === undefined || root === undefined) return open;
    const started = new TerminalSession({ root, path }, fontSize, shellConnection(path, pane));
    started.setAppearance(theme, fontSize);
    sessions.current.set(pane, started);
    return started;
  };

  useEffect(() => {
    for (const open of sessions.current.values()) open.setAppearance(theme, fontSize);
  }, [theme, fontSize]);

  useEffect(() => {
    for (const [pane, open] of sessions.current) {
      if (open.place.root !== root || pane in folders) continue;
      open.dispose();
      sessions.current.delete(pane);
    }
  }, [root, folders]);

  useEffect(() => {
    const open = sessions.current;
    return () => open.forEach((item) => item.dispose());
  }, []);

  const at = (name: string, worktree: string) => {
    const tabs = setOf(state, name);
    const active = currentTab(tabs)?.active;
    const change = (edit: (set: TabSet) => TabSet) => 
      update((current) => {
        const next = withSet(current, name, edit);
        return next === current ? current : settled(next);
      });
    const start = (edit: (set: TabSet, pane: string) => TabSet) => {
      const pane = newPane();
      update((current) => settled(withSet(withPane(current, pane, worktree), name, (set) => edit(set, pane))));
    };
    return {
      tabs,
      active,
      session,
      open: () => start(addTab),
      split: (direction: SplitDirection) => start((set, pane) => (active === undefined ? addTab(set, pane) : splitPane(set, active, direction, pane))),
      close: (pane: string) => change((set) => closePane(set, pane)),
      closeTab: (id: string) => change((set) => takeTab(set, id)),
      reopen: (pane: string) => {
        const ended = session(pane);
        if (ended && ended.place.root !== root) return ended.printLast(failureLine(t("cannotReopen"), [t("folderIsNoLongerAnOpen", { folder: ended.place.root })]));
        start((set, next) => renamePane(set, pane, next));
      },
      select: (pane: string) => change((set) => selectPane(set, pane)),
      resize: (tab: string, path: SplitStep[], ratio: number) => change((set) => setRatio(set, tab, path, ratio)),
    };
  };

  return { at, session };
}

export type Terminals = ReturnType<ReturnType<typeof useTerminals>["at"]>;
