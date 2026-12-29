import { NO_TABS, addTab, isTabSet, panesOf, putTab, takeTab } from "./terminalLayout.ts";
import type { TabSet } from "./terminalLayout.ts";
import { EMPTY_CENTRE, isCentre, keepTabs, openTab, tabKey, tabsOf } from "./workspaceLayout.ts";
import type { Centre } from "./workspaceLayout.ts";
import type { RunningShell } from "./core.ts";

export interface TerminalBook {
  sets: Record<string, TabSet>;
  folders: Record<string, string>;
}

export interface WorkspaceState {
  worktree?: string;
  centre: Centre;
  terminals: TerminalBook;
}

export const EMPTY_WORKSPACE: WorkspaceState = { centre: EMPTY_CENTRE, terminals: { sets: {}, folders: {} } };

const CENTRE_PREFIX = "tab:";
export const panelSet = (worktree: string): string => `panel:${worktree}`;
export const centreSet = (tab: string): string => `${CENTRE_PREFIX}${tab}`;
export const setOf = (state: WorkspaceState, name: string): TabSet => state.terminals.sets[name] ?? NO_TABS;

export function withSet(state: WorkspaceState, name: string, change: (set: TabSet) => TabSet): WorkspaceState {
  const set = setOf(state, name);
  const next = change(set);
  return next === set ? state : { ...state, terminals: { ...state.terminals, sets: { ...state.terminals.sets, [name]: next } } };
}

export function withPane(state: WorkspaceState, pane: string, worktree: string): WorkspaceState {
  return { ...state, terminals: { ...state.terminals, folders: { ...state.terminals.folders, [pane]: worktree } } };
}

export function withRunning(state: WorkspaceState, running: RunningShell[]): WorkspaceState {
  return running.reduce((current, { path, pane }) => {
    if (pane in current.terminals.folders) return current;
    return withSet(withPane(current, pane, path), panelSet(path), (set) => ({ ...addTab(set, pane), current: set.current ?? pane }));
  }, state);
}

export function terminalToCentre(state: WorkspaceState, worktree: string, id: string): WorkspaceState {
  const tab = setOf(state, panelSet(worktree)).tabs.find((item) => item.id === id);
  if (!tab) return state;
  const moved = withSet(
    withSet(state, panelSet(worktree), (set) => takeTab(set, id)),
    centreSet(id),
    () => putTab(NO_TABS, tab),
  );
  return settled({ ...moved, centre: openTab(state.centre, { kind: "terminal", id, worktree }) });
}

export function terminalToPanel(state: WorkspaceState, id: string): WorkspaceState {
  const owner = tabsOf(state.centre).find((tab) => tab.kind === "terminal" && tab.id === id);
  const [tab] = setOf(state, centreSet(id)).tabs;
  if (!owner || !tab) return state;
  const moved = withSet(
    withSet(state, centreSet(id), () => NO_TABS),
    panelSet(owner.worktree),
    (set) => putTab(set, tab),
  );
  return settled(moved);
}

export function settled(state: WorkspaceState): WorkspaceState {
  const centre = keepTabs(state.centre, (tab) => tab.kind !== "terminal" || setOf(state, centreSet(tab.id)).tabs.length > 0);
  const shown = new Set(tabsOf(centre).map(tabKey));
  const isUsed = ([name, set]: [string, TabSet]) => set.tabs.length > 0 && (!name.startsWith(CENTRE_PREFIX) || shown.has(`terminal:${name.slice(CENTRE_PREFIX.length)}`));
  const sets = Object.fromEntries(Object.entries(state.terminals.sets).filter(isUsed));
  const panes = new Set(panesIn(sets));
  return { ...state, centre, terminals: { sets, folders: Object.fromEntries(Object.entries(state.terminals.folders).filter(([pane]) => panes.has(pane))) } };
}

export function withAgents(state: WorkspaceState, places: Map<number, string[]>, commands: Map<number, string[]>): WorkspaceState {
  const isIn = (known: Map<number, string[]>, id: number, worktree: string) => known.get(id)?.includes(worktree) ?? false;
  const centre = keepTabs(state.centre, (tab) => (tab.kind === "agent" ? isIn(places, tab.session, tab.worktree) : tab.kind !== "command" || isIn(commands, tab.terminal, tab.worktree)));
  return centre === state.centre ? state : { ...state, centre };
}

export function withPast(state: WorkspaceState, opened: ReadonlySet<string>): WorkspaceState {
  const centre = keepTabs(state.centre, (tab) => tab.kind !== "history" || opened.has(tab.session));
  return centre === state.centre ? state : { ...state, centre };
}

export function withoutWorktree(state: WorkspaceState, worktree: string): WorkspaceState {
  const { [panelSet(worktree)]: _closed, ...sets } = state.terminals.sets;
  return settled({
    centre: keepTabs(state.centre, (tab) => tab.worktree !== worktree),
    terminals: { ...state.terminals, sets },
    worktree: state.worktree === worktree ? undefined : state.worktree,
  });
}

export const panesIn = (sets: Record<string, TabSet>): string[] => Object.values(sets).flatMap((set) => set.tabs.flatMap((tab) => panesOf(tab.tree)));

export function isWorkspaceState(value: unknown): value is WorkspaceState {
  const state = value as WorkspaceState | null;
  if (typeof state !== "object" || state === null || !isCentre(state.centre)) return false;
  if (state.worktree !== undefined && typeof state.worktree !== "string") return false;
  const { sets, folders } = state.terminals ?? {};
  if (typeof sets !== "object" || sets === null || typeof folders !== "object" || folders === null) return false;
  return Object.values(sets).every(isTabSet) && panesIn(sets).every((pane) => typeof folders[pane] === "string");
}
