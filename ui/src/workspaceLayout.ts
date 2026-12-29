import { isPaneTree, panesOf, removePane, replacePane, resizePane } from "./terminalLayout.ts";
import type { PaneTree, SplitDirection, SplitStep } from "./terminalLayout.ts";

export type WorkTab =
  | { kind: "agent"; session: number; worktree: string }
  | { kind: "diff"; worktree: string; branch?: string }
  | { kind: "file"; path: string; worktree: string; isPreview?: boolean; revision?: "HEAD" }
  | { kind: "terminal"; id: string; worktree: string }
  | { kind: "command"; terminal: number; worktree: string }
  | { kind: "history"; session: string; worktree: string; isPreview?: boolean };

export interface TabGroup {
  tabs: WorkTab[];
  current?: string;
}

export interface Centre {
  tree: PaneTree;
  groups: Record<string, TabGroup>;
  active: string;
}

export type Side = "left" | "right" | "up" | "down";

const FIRST_GROUP = "main";
export const EMPTY_CENTRE: Centre = { tree: FIRST_GROUP, groups: { [FIRST_GROUP]: { tabs: [] } }, active: FIRST_GROUP };

export function tabKey(tab: WorkTab): string {
  if (tab.kind === "agent") return `agent:${tab.session}`;
  if (tab.kind === "diff") return tab.branch === undefined ? `diff:${tab.worktree}` : `branch:${JSON.stringify([tab.worktree, tab.branch])}`;
  if (tab.kind === "command") return `command:${tab.terminal}`;
  if (tab.kind === "history") return `history:${tab.session}`;
  return tab.kind === "file" ? `file:${tab.revision ? `${tab.revision}:` : ""}${tab.path}` : `terminal:${tab.id}`;
}

export const isPassing = (tab: WorkTab): tab is Extract<WorkTab, { kind: "file" | "history" }> => (tab.kind === "file" || tab.kind === "history") && tab.isPreview === true;

export const tabsOf = (centre: Centre): WorkTab[] => panesOf(centre.tree).flatMap((group) => centre.groups[group]!.tabs);
export const currentOf = (group: TabGroup): WorkTab | undefined => group.tabs.find((tab) => tabKey(tab) === group.current);
export const activeTab = (centre: Centre): WorkTab | undefined => currentOf(centre.groups[centre.active]!);
export const groupOf = (centre: Centre, key: string): string | undefined => Object.keys(centre.groups).find((id) => centre.groups[id]!.tabs.some((tab) => tabKey(tab) === key));

export function openTab(centre: Centre, tab: WorkTab): Centre {
  const key = tabKey(tab);
  const owner = groupOf(centre, key);
  if (owner !== undefined) {
    const pinned = (tab.kind === "file" || tab.kind === "history") && !tab.isPreview ? withGroup(centre, owner, (group) => ({ ...group, tabs: group.tabs.map((item) => (tabKey(item) === key ? tab : item)) })) : centre;
    return selectTab(pinned, key);
  }
  return withGroup(centre, centre.active, ({ tabs, current }) => {
    const at = isPassing(tab) ? tabs.findIndex(isPassing) : -1;
    if (at >= 0) return { tabs: tabs.with(at, tab), current: key };
    const here = tabs.findIndex((item) => tabKey(item) === current);
    const kin = tabs.findLastIndex((item) => item.worktree === tab.worktree);
    const after = here >= 0 && tabs[here]!.worktree !== tab.worktree && kin >= 0 ? kin : here;
    return { tabs: tabs.toSpliced(after + 1, 0, tab), current: key };
  });
}

export function selectTab(centre: Centre, key: string): Centre {
  const owner = groupOf(centre, key);
  if (owner === undefined) return centre;
  if (centre.active === owner && centre.groups[owner]!.current === key) return centre;
  return { ...withGroup(centre, owner, (group) => ({ ...group, current: key })), active: owner };
}

export const selectGroup = (centre: Centre, group: string): Centre => (centre.active === group || !centre.groups[group] ? centre : { ...centre, active: group });

export function closeTab(centre: Centre, key: string): Centre {
  const owner = groupOf(centre, key);
  return owner === undefined ? centre : withoutEmpty(take(centre, owner, key), owner);
}

export const closeGroup = (centre: Centre, group: string): Centre => withoutEmpty(withGroup(centre, group, () => ({ tabs: [] })), group);

export type CloseScope = "others" | "right" | "tree";

export function tabsToClose(centre: Centre, key: string, scope: CloseScope): WorkTab[] {
  const owner = groupOf(centre, key);
  if (owner === undefined) return [];
  const tabs = centre.groups[owner]!.tabs;
  const at = tabs.findIndex((tab) => tabKey(tab) === key);
  if (scope === "right") return tabs.slice(at + 1);
  if (scope === "tree") return tabs.filter((tab) => tab.worktree === tabs[at]!.worktree);
  return tabs.filter((_, index) => index !== at);
}

export function splitGroup(centre: Centre, direction: SplitDirection, next: string): Centre {
  const { active } = centre;
  const group = centre.groups[active]!;
  const moved = group.tabs.length > 1 ? currentOf(group) : undefined;
  const left = moved ? take(centre, active, tabKey(moved)) : centre;
  return {
    tree: replacePane(left.tree, active, { direction, ratio: 0.5, first: active, second: next }),
    groups: { ...left.groups, [next]: moved ? { tabs: [moved], current: tabKey(moved) } : { tabs: [] } },
    active: next,
  };
}

export function moveTab(centre: Centre, key: string, target: string, index: number): Centre {
  const owner = groupOf(centre, key);
  const tab = owner && centre.groups[owner]!.tabs.find((item) => tabKey(item) === key);
  if (!owner || !tab || !centre.groups[target]) return centre;
  const from = centre.groups[owner]!.tabs.indexOf(tab);
  const at = owner === target && from < index ? index - 1 : index;
  const placed = withGroup(take(centre, owner, key), target, ({ tabs }) => ({ tabs: tabs.toSpliced(at, 0, tab), current: key }));
  return withoutEmpty({ ...placed, active: target }, owner);
}

export function moveToSide(centre: Centre, key: string, target: string, side: Side, next: string): Centre {
  const owner = groupOf(centre, key);
  if (!owner || !centre.groups[target] || (owner === target && centre.groups[owner]!.tabs.length === 1)) return centre;
  const direction = side === "left" || side === "right" ? "row" : "column";
  const isBefore = side === "left" || side === "up";
  const tree = replacePane(centre.tree, target, { direction, ratio: 0.5, first: isBefore ? next : target, second: isBefore ? target : next });
  return moveTab({ ...centre, tree, groups: { ...centre.groups, [next]: { tabs: [] } } }, key, next, 0);
}

export const resizeGroups = (centre: Centre, path: SplitStep[], ratio: number): Centre => ({ ...centre, tree: resizePane(centre.tree, path, ratio) });

export function keepTabs(centre: Centre, isWanted: (tab: WorkTab) => boolean): Centre {
  return tabsOf(centre)
    .filter((tab) => !isWanted(tab))
    .reduce((left, tab) => closeTab(left, tabKey(tab)), centre);
}

export function isCentre(value: unknown): value is Centre {
  const centre = value as Centre | null;
  if (typeof centre !== "object" || centre === null || typeof centre.groups !== "object" || centre.groups === null || !isPaneTree(centre.tree)) return false;
  const leaves = panesOf(centre.tree);
  const ids = Object.keys(centre.groups);
  if (leaves.length !== ids.length || new Set(leaves).size !== ids.length || !leaves.every((id) => ids.includes(id)) || !ids.includes(centre.active)) return false;
  if (!Object.values(centre.groups).every((group) => Array.isArray(group?.tabs) && group.tabs.every(isWorkTab))) return false;
  const keys = tabsOf(centre).map(tabKey);
  return new Set(keys).size === keys.length && Object.values(centre.groups).every((group) => (group.tabs.length === 0 ? group.current === undefined : currentOf(group) !== undefined));
}

function isWorkTab(value: unknown): value is WorkTab {
  const tab = value as WorkTab | null;
  if (typeof tab !== "object" || tab === null || typeof tab.worktree !== "string") return false;
  if (tab.kind === "agent") return typeof tab.session === "number";
  if (tab.kind === "command") return typeof tab.terminal === "number";
  if (tab.kind === "file") return typeof tab.path === "string" && (tab.revision === undefined || tab.revision === "HEAD");
  if (tab.kind === "history") return typeof tab.session === "string";
  if (tab.kind === "terminal") return typeof tab.id === "string";
  return tab.kind === "diff" && (tab.branch === undefined || typeof tab.branch === "string");
}

function withGroup(centre: Centre, id: string, change: (group: TabGroup) => TabGroup): Centre {
  return { ...centre, groups: { ...centre.groups, [id]: change(centre.groups[id]!) } };
}

function take(centre: Centre, id: string, key: string): Centre {
  return withGroup(centre, id, ({ tabs, current }) => {
    const index = tabs.findIndex((tab) => tabKey(tab) === key);
    const left = tabs.toSpliced(index, 1);
    const next = left[index] ?? left.at(-1);
    return { tabs: left, current: current === key ? next && tabKey(next) : current };
  });
}

function withoutEmpty(centre: Centre, id: string): Centre {
  if (centre.groups[id]!.tabs.length > 0) return centre;
  const tree = removePane(centre.tree, id);
  if (tree === undefined) return centre;
  const { [id]: _closed, ...groups } = centre.groups;
  return { tree, groups, active: centre.active === id ? panesOf(tree)[0]! : centre.active };
}
