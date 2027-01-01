import { useEffect } from "react";
import { AgentIcon, CommitIcon, DiffIcon, PlusIcon, RefreshIcon, RightBarIcon, SidebarIcon, SplitDownIcon, SplitRightIcon, TerminalIcon, ToCentreIcon, ToPanelIcon } from "../kit";
import type { Command } from "../kit";
import { RIGHT_PANELS } from "./SideBars";
import type { RightPanel } from "./SideBars";
import { useStable } from "./useStable";
import { isGitKey } from "./useStepKeys";
import { t } from "../language";

type Action = "review" | "request" | "agent" | "terminal" | "git" | "diff" | "reload" | "raise" | "lower" | "split-row" | "split-column" | "left" | "dock" | "right";

interface CommandInput {
  actions: Record<Action, (() => void) | undefined>;
  isLeftShown: boolean;
  isRightShown: boolean;
  others: Command[];
  onOther: (id: string) => void;
  onShow: () => void;
  onPanel: (panel: RightPanel) => void;
  onTogglePanel: (panel: RightPanel) => void;
  onCloseTab: (() => void) | undefined;
}

const PANEL_KEYS: Record<string, RightPanel> = { KeyE: "files", KeyF: "search", KeyR: "changes", KeyM: "comments" };

function wantedBy(event: KeyboardEvent): { panel: RightPanel } | { action: Action | "close" } | undefined {
  const { code, shiftKey, altKey } = event;
  const isCommand = event.metaKey && !event.ctrlKey;
  if (event.ctrlKey && !event.metaKey && !altKey && code === "Backquote") return { action: shiftKey ? "terminal" : "dock" };
  if (isGitKey(event)) return { action: "git" };
  if (event.metaKey && event.ctrlKey && code === "KeyI") return { panel: "ask" };
  if (!isCommand) return undefined;
  if (altKey) return code === "KeyB" ? { action: "right" } : undefined;
  if (shiftKey && PANEL_KEYS[code]) return { panel: PANEL_KEYS[code] };
  if (code === "Backslash") return { action: shiftKey ? "split-column" : "split-row" };
  if (shiftKey) return undefined;
  if (code === "KeyN") return { action: "agent" };
  return code === "KeyW" ? { action: "close" } : undefined;
}

export function useWorkspaceCommands({ actions, isLeftShown, isRightShown, others, onOther, onShow, onPanel, onTogglePanel, onCloseTab }: CommandInput) {
  const workspace = "Workspace";
  const layout = t("layout");
  const entry = (action: Action, label: string, group: string, icon: Command["icon"], shortcut?: string) => ({ id: `ws:${action}`, label, group, icon, shortcut, run: actions[action] });
  const own = [
    entry("review", t("diffNeedsReview"), workspace, <DiffIcon />),
    entry("request", t("assignTaskWithContext"), workspace, <AgentIcon />),
    entry("agent", t("newAgentSession"), workspace, <PlusIcon />, "⌘N"),
    entry("terminal", t("newTerminal"), workspace, <TerminalIcon />, "⌃⇧`"),
    entry("git", t("worktreeGit"), workspace, <CommitIcon />, "⌃⇧G"),
    entry("diff", t("worktreeDiff"), workspace, <DiffIcon />),
    ...(Object.keys(RIGHT_PANELS) as RightPanel[]).map((id) => ({ id: `ws:${id}`, label: RIGHT_PANELS[id].title, group: t("rightPanel"), icon: RIGHT_PANELS[id].icon, shortcut: RIGHT_PANELS[id].shortcut, run: () => onPanel(id) })),
    entry("reload", t("reloadWorktrees"), workspace, <RefreshIcon />),
    entry("raise", t("moveTerminalToCenter"), "Terminal", <ToCentreIcon />),
    entry("lower", t("moveTerminalToBottomPanel"), "Terminal", <ToPanelIcon />),
    entry("split-row", t("splitTabGroupRight"), layout, <SplitRightIcon />, "⌘\\"),
    entry("split-column", t("splitTabGroupDown"), layout, <SplitDownIcon />, "⇧⌘\\"),
    entry("left", isLeftShown ? t("hideSidebar") : t("showSidebar"), layout, <SidebarIcon />, "⌘B"),
    entry("dock", t("toggleBottomPanel"), layout, <TerminalIcon />, "⌃`"),
    entry("right", isRightShown ? t("hideRightPanel") : t("showRightPanel"), layout, <RightBarIcon />, "⌥⌘B"),
  ].filter(({ run }) => run);

  const run = (id: string) => {
    const command = own.find((item) => item.id === id);
    if (!command) return onOther(id);
    onShow();
    command.run!();
  };
  const onKey = useStable((event: KeyboardEvent) => {
    const wanted = wantedBy(event);
    if (!wanted || ("action" in wanted && wanted.action === "close" && !onCloseTab)) return;
    event.preventDefault();
    if ("panel" in wanted) onTogglePanel(wanted.panel);
    else if (wanted.action === "close") onCloseTab!();
    else run(`ws:${wanted.action}`);
  });
  useEffect(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  return { commands: [...own.map(({ run: _, ...command }) => command), ...others], run };
}
