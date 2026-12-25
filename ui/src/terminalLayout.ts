export type SplitDirection = "row" | "column";
export type PaneTree = string | { direction: SplitDirection; ratio: number; first: PaneTree; second: PaneTree };
export type SplitStep = "first" | "second";

export interface TerminalTab {
  id: string;
  tree: PaneTree;
  active: string;
}

export interface TabSet {
  tabs: TerminalTab[];
  current: string | undefined;
}

export const NO_TABS: TabSet = { tabs: [], current: undefined };
const MIN_RATIO = 0.1;

export function panesOf(tree: PaneTree): string[] {
  return typeof tree === "string" ? [tree] : [...panesOf(tree.first), ...panesOf(tree.second)];
}

export function currentTab(set: TabSet): TerminalTab | undefined {
  return set.tabs.find((tab) => tab.id === set.current);
}

export function addTab(set: TabSet, pane: string): TabSet {
  return { tabs: [...set.tabs, { id: pane, tree: pane, active: pane }], current: pane };
}

export function splitPane(set: TabSet, target: string, direction: SplitDirection, pane: string): TabSet {
  return updateTab(set, target, (tab) => ({ ...tab, active: pane, tree: replacePane(tab.tree, target, { direction, ratio: 0.5, first: target, second: pane }) }));
}

export function selectPane(set: TabSet, pane: string): TabSet {
  const owner = set.tabs.find((tab) => panesOf(tab.tree).includes(pane));
  if (!owner || (owner.active === pane && set.current === owner.id)) return set;
  return { ...updateTab(set, pane, (tab) => ({ ...tab, active: pane })), current: owner.id };
}

export function closePane(set: TabSet, pane: string): TabSet {
  const index = set.tabs.findIndex((tab) => panesOf(tab.tree).includes(pane));
  const owner = set.tabs[index];
  if (!owner) return set;
  const tree = removePane(owner.tree, pane);
  if (tree === undefined) {
    const tabs = set.tabs.filter((tab) => tab !== owner);
    const current = set.current === owner.id ? (tabs[index] ?? tabs[index - 1])?.id : set.current;
    return { tabs, current };
  }
  const order = panesOf(owner.tree);
  const left = panesOf(tree);
  const active = owner.active === pane ? (left[Math.max(0, order.indexOf(pane) - 1)] ?? left[0]!) : owner.active;
  return updateTab(set, pane, (tab) => ({ ...tab, tree, active }));
}

export function renamePane(set: TabSet, pane: string, next: string): TabSet {
  return updateTab(set, pane, (tab) => ({ ...tab, active: tab.active === pane ? next : tab.active, tree: replacePane(tab.tree, pane, next) }));
}

export function setRatio(set: TabSet, tabId: string, path: SplitStep[], ratio: number): TabSet {
  return { ...set, tabs: set.tabs.map((tab) => (tab.id === tabId ? { ...tab, tree: resizePane(tab.tree, path, ratio) } : tab)) };
}

function updateTab(set: TabSet, pane: string, change: (tab: TerminalTab) => TerminalTab): TabSet {
  return { ...set, tabs: set.tabs.map((tab) => (panesOf(tab.tree).includes(pane) ? change(tab) : tab)) };
}

export function replacePane(tree: PaneTree, target: string, next: PaneTree): PaneTree {
  if (typeof tree === "string") return tree === target ? next : tree;
  return { ...tree, first: replacePane(tree.first, target, next), second: replacePane(tree.second, target, next) };
}

export function removePane(tree: PaneTree, target: string): PaneTree | undefined {
  if (typeof tree === "string") return tree === target ? undefined : tree;
  const first = removePane(tree.first, target);
  const second = removePane(tree.second, target);
  if (first === undefined) return second;
  return second === undefined ? first : { ...tree, first, second };
}

export function resizePane(tree: PaneTree, [step, ...rest]: SplitStep[], ratio: number): PaneTree {
  if (typeof tree === "string") return tree;
  return step === undefined ? { ...tree, ratio: Math.min(1 - MIN_RATIO, Math.max(MIN_RATIO, ratio)) } : { ...tree, [step]: resizePane(tree[step], rest, ratio) };
}

export function isPaneTree(value: unknown): value is PaneTree {
  if (typeof value === "string") return value !== "";
  const tree = value as Exclude<PaneTree, string> | null;
  if (typeof tree !== "object" || tree === null) return false;
  const isSplit = (tree.direction === "row" || tree.direction === "column") && typeof tree.ratio === "number" && tree.ratio >= MIN_RATIO && tree.ratio <= 1 - MIN_RATIO;
  return isSplit && isPaneTree(tree.first) && isPaneTree(tree.second);
}

export function isTabSet(value: unknown): value is TabSet {
  const set = value as TabSet | null;
  if (typeof set !== "object" || set === null || !Array.isArray(set.tabs)) return false;
  const areTabs = set.tabs.every((tab) => typeof tab?.id === "string" && isPaneTree(tab.tree) && panesOf(tab.tree).includes(tab.active));
  if (!areTabs) return false;
  const panes = set.tabs.flatMap((tab) => panesOf(tab.tree));
  return new Set(panes).size === panes.length && (set.tabs.length === 0 ? set.current === undefined : currentTab(set) !== undefined);
}

export function takeTab(set: TabSet, id: string): TabSet {
  const taken = set.tabs.find((tab) => tab.id === id);
  return taken ? panesOf(taken.tree).reduce(closePane, set) : set;
}

export function putTab(set: TabSet, tab: TerminalTab): TabSet {
  return { tabs: [...set.tabs, tab], current: tab.id };
}
