import type { MouseEvent, ReactNode } from "react";
import { copyText } from "../clipboard";
import { sessionMenu, tabMenu, treeMenu } from "../contextMenus";
import type { MenuSpec } from "../contextMenus";
import { failureReason, forgetAgentSession, stopAgentSession, stopWorktreeCommand } from "../core";
import type { WorktreeChoice } from "../core";
import { AgentIcon, BranchIcon, CloseIcon, ContextMenu, CopyIcon, DiffIcon, FileIcon, FoldIcon, SplitDownIcon, SplitRightIcon, StopIcon, ToPanelIcon, UnfoldIcon, useContextMenu } from "../kit";
import type { MenuItem } from "../kit/MenuList";
import { groupOf, selectTab, splitGroup, tabKey, tabsOf, tabsToClose } from "../workspaceLayout";
import type { Centre, CloseScope, WorkTab } from "../workspaceLayout";
import { branchName } from "./ReviewContext";
import { isActive } from "./useAgents";
import type { Agents, ShownAgent } from "./useAgents";
import { commandAt } from "./workspaceTabs";
import type { WorktreeLookup } from "./worktreeLookup";
import { placeLabel } from "./worktrees";
import { t } from "../language";

const ICONS: Record<string, ReactNode> = {
  close: <CloseIcon />,
  "close-others": <CloseIcon />,
  "close-right": <CloseIcon />,
  "close-tree": <CloseIcon />,
  "split-row": <SplitRightIcon />,
  "split-column": <SplitDownIcon />,
  keep: <FileIcon />,
  "copy-path": <CopyIcon />,
  "copy-relative": <CopyIcon />,
  "copy-branch": <BranchIcon />,
  stop: <StopIcon />,
  lower: <ToPanelIcon />,
  agent: <AgentIcon />,
  diff: <DiffIcon />,
  open: <AgentIcon />,
  forget: <CloseIcon />,
  fold: <FoldIcon />,
  unfold: <UnfoldIcon />,
};
const itemsOf = (specs: MenuSpec[]): MenuItem[] => specs.map((spec) => ({ ...spec, icon: ICONS[spec.id] }));

interface MenuInput {
  root: string | undefined;
  centre: Centre;
  trees: WorktreeLookup;
  agents: Agents;
  sessions: ShownAgent[];
  nameOf: (tab: WorkTab) => string;
  onArrange: (change: (centre: Centre) => Centre) => void;
  onClose: (tab: WorkTab) => void;
  onShow: (tab: WorkTab) => void;
  onLower: (terminal: string) => void;
  onNewAgent: (worktree: WorktreeChoice, anchor?: HTMLElement) => void;
  onSession: (session: ShownAgent) => void;
  onWorktree: (worktree: string) => void;
  onFailure: (reason: string) => void;
}

export function useWorkspaceMenus({ root, centre, trees, agents, sessions, nameOf, onArrange, onClose, onShow, onLower, onNewAgent, onSession, onWorktree, onFailure }: MenuInput) {
  const { menu, open, close } = useContextMenu();
  const attempt = (work: Promise<unknown>) => void work.catch((reason: unknown) => onFailure(failureReason(reason)));
  const copy = (text: string) => attempt(copyText(text));
  const change = (work: Promise<unknown>) => attempt(work.then(() => agents.refresh()));
  const closeAll = (tab: WorkTab, scope: CloseScope) => tabsToClose(centre, tabKey(tab), scope).forEach(onClose);

  const openTabMenu = (event: MouseEvent, tab: WorkTab) => {
    const key = tabKey(tab);
    const owned = centre.groups[groupOf(centre, key) ?? centre.active]!.tabs;
    const at = owned.findIndex((item) => tabKey(item) === key);
    const session = tab.kind === "agent" ? sessions.find(({ id }) => id === tab.session) : undefined;
    const command = tab.kind === "command" ? commandAt(sessions, tab.terminal)?.command : undefined;
    const specs = tabMenu({ kind: tab.kind, isPreview: tab.kind === "file" && tab.isPreview === true, hasOthers: owned.length > 1, hasRight: at < owned.length - 1, isRunning: command ? command.state === "running" : session !== undefined && isActive(session) });
    open(event, `Tab ${nameOf(tab)}`, itemsOf(specs), (id) => {
      if (id === "close") onClose(tab);
      else if (id === "close-others") closeAll(tab, "others");
      else if (id === "close-right") closeAll(tab, "right");
      else if (id === "close-tree") closeAll(tab, "tree");
      else if (id === "split-row" || id === "split-column") onArrange((current) => splitGroup(selectTab(current, key), id === "split-row" ? "row" : "column", crypto.randomUUID()));
      else if (id === "keep" && tab.kind === "file") onShow({ ...tab, isPreview: false });
      else if (id === "copy-path") copy(tab.kind === "file" ? tab.path : (trees.find(tab.worktree)?.path ?? root ?? tab.worktree));
      else if (id === "copy-relative" && tab.kind === "file") {
        const { folder, name } = placeLabel(tab.worktree, tab.path);
        copy([folder, name].filter(Boolean).join("/"));
      } else if (id === "copy-branch") copy(session?.branch ?? trees.branchOf(tab.worktree));
      else if (id === "stop" && command) change(stopWorktreeCommand(command.terminal));
      else if (id === "stop" && session) change(stopAgentSession(session.id));
      else if (id === "lower" && tab.kind === "terminal") onLower(tab.id);
    });
  };
  const openRunMenu = (event: MouseEvent, tab: WorkTab, fold: { isFolded: boolean; toggle: () => void }) => {
    const tree = trees.find(tab.worktree);
    const specs: MenuSpec[] = [{ id: fold.isFolded ? "unfold" : "fold", label: fold.isFolded ? t("expandGroup") : t("collapseGroup") }, { id: "agent", label: t("newAgentSessionInThisWorktree"), badge: "⌘N", disabled: !tree, tip: tree ? undefined : t("worktreeIsNoLongerAvailable") }, { id: "close-tree", label: t("closeTabsOfThisWorktreeWorkspace"), startsGroup: true }];
    open(event, t("groupName", { name: trees.branchOf(tab.worktree) }), itemsOf(specs), (id) => {
      if (id === "fold" || id === "unfold") fold.toggle();
      else if (id === "agent" && tree) onNewAgent(tree);
      else if (id === "close-tree") closeAll(tab, "tree");
    });
  };
  const openTreeMenu = (event: MouseEvent, worktree: WorktreeChoice) => {
    if (worktree.id === null) return;
    const id = worktree.id;
    const anchor = event.currentTarget as HTMLElement;
    const owned = tabsOf(centre).filter((tab) => tab.worktree === id);
    open(event, branchName(worktree), itemsOf(treeMenu({ hasTabs: owned.length > 0, hasBranch: worktree.branch !== null })), (picked) => {
      if (picked === "agent") onNewAgent(worktree, anchor);
      else if (picked === "diff") onWorktree(id);
      else if (picked === "copy-path") copy(worktree.path);
      else if (picked === "copy-branch" && worktree.branch) copy(worktree.branch);
      else if (picked === "close-tree") owned.forEach(onClose);
    });
  };
  const openSessionMenu = (event: MouseEvent, session: ShownAgent) => {
    open(event, session.name, itemsOf(sessionMenu({ isRunning: isActive(session) })), (picked) => {
      if (picked === "open") onSession(session);
      else if (picked === "stop") change(stopAgentSession(session.id));
      else if (picked === "forget") change(forgetAgentSession(session.id));
      else if (picked === "copy-branch") copy(session.branch);
      else if (picked === "copy-path") copy(session.worktree);
    });
  };
  return { openTabMenu, openRunMenu, openTreeMenu, openSessionMenu, menu: menu && <ContextMenu menu={menu} onClose={close} /> };
}
