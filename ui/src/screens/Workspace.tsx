import type { AskCitation } from "../ask";
import { diffSources, toggleSource } from "../sessionDiff";
import { SessionChanges } from "./SessionChanges";
import { receivers, supportsHandoff, verifyHandoff } from "../handoff";
import { useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, MouseEvent, ReactNode } from "react";
import { copyText } from "../clipboard";
import { sessionMenu, tabMenu, treeMenu } from "../contextMenus";
import type { MenuSpec } from "../contextMenus";
import { createRequestSender, recordReview, reviewItems, reviewProgress, worktreeRevision } from "../agentWorkflow";
import type { AgentRequest as Request, ContextAttachment, ReviewProgress } from "../agentWorkflow";
import { hasMoved, listedBranches, trailText, versionOf } from "../branchTrail";
import type { BranchGroups } from "../branchTrail";
import { listConfiguredAgents, readHandoff, failureReason, forgetAgentSession, listAgentSessions, listTerminals, openRelease, pasteTerminal, stopAgentSession, stopWorktreeCommand, writeTerminal } from "../core";
import type { AgentSession, CompareMode, ExactHit, Failure, InboxItem, Meta, OpenedFolder, PastSession, WorktreeChoice } from "../core";
import type { InterfaceStore } from "../interfaceStore";
import {
  AgentBrandIcon,
  AgentIcon,
  ClockIcon,
  CloseIcon,
  ContextMenu,
  CommitIcon,
  CopyIcon,
  AppShell,
  BranchIcon,
  Button,
  CodeSearchIcon,
  DEFAULT_SHELL_LAYOUT,
  DiffIcon,
  FileIcon,
  FlowMark,
  FoldIcon,
  FolderIcon,
  PlusIcon,
  RefreshIcon,
  RightBarIcon,
  SearchIcon,
  Separator,
  Sidebar,
  SidebarIcon,
  SplitDownIcon,
  SplitRightIcon,
  TerminalIcon,
  StopIcon,
  ToCentreIcon,
  ToPanelIcon,
  UnfoldIcon,
  useContextMenu,
  clamp,
} from "../kit";
import type { Command, DiffMode, ShellLayout } from "../kit";
import { fileSourceKey, nameIn, pathIn } from "../searchHits";
import type { SplitDirection } from "../terminalLayout";
import { activeTab, closeGroup, closeTab, groupOf, isPassing, moveTab, moveToSide, openTab, resizeGroups, selectGroup, selectTab, splitGroup, tabKey, tabsOf, tabsToClose } from "../workspaceLayout";
import type { Centre, CloseScope, WorkTab } from "../workspaceLayout";
import type { MenuItem } from "../kit/MenuList";
import { commandName, commandPlaces, commandText, commandsOf } from "../worktreeCommands";
import { EMPTY_WORKSPACE, centreSet, isWorkspaceState, panelSet, terminalToCentre, terminalToPanel, withAgents, withPast, withRunning, withoutWorktree } from "../workspaceState";
import type { WorkspaceState } from "../workspaceState";
import { SidebarLists } from "./ActivityList";
import { AgentFace } from "./AgentParts";
import { AgentTab } from "./AgentTab";
import { AgentRequest } from "./AgentRequest";
import { CentreTerminal } from "./CentreTerminal";
import { CommandState, CommandTab } from "./CommandTab";
import { AskPanel } from "./AskPanel";
import { CommentsPanel } from "./CommentsPanel";
import { DiffTab } from "./DiffTab";
import { FailureNotice } from "./FailureNotice";
import { FileTab } from "./FileTab";
import { FolderChanges } from "./FolderChanges";
import type { LineGoal } from "./FileTab";
import { FilesPanel } from "./FilesPanel";
import type { TreeGoal } from "./FilesPanel";
import { InboxBell, InboxToasts } from "./Inbox";
import { HistoryTab } from "./HistoryTab";
import { NewAgent } from "./NewAgent";
import { QuickOpen } from "./QuickOpen";
import { ReviewKeeper, ReviewShelf, ReviewView, branchName, firstChoice, notesKey, reviewKey, usableMode } from "./ReviewContext";
import type { FileGoal } from "./ReviewContext";
import { GitDialog } from "./GitDialog";
import type { ChangeView, GitGoal } from "./GitDialog";
import { ReviewFilesPanel } from "./ReviewFilesPanel";
import { SearchPanel } from "./SearchPanel";
import { RenderBoundary } from "./RenderBoundary";
import type { AskLimits } from "./settingsCatalog";
import { RIGHT_PANELS, RightIcons } from "./SideBars";
import type { RightPanel } from "./SideBars";
import { TabGroups } from "./TabGroups";
import type { TabFace } from "./TabGroups";
import { START_DOCK, TerminalDock, isDockLayout, unfolded } from "./TerminalDock";
import { isActive } from "./useAgents";
import type { Agents, ShownAgent } from "./useAgents";
import { useCodeSearch } from "./useCodeSearch";
import type { SearchToggle } from "./useCodeSearch";
import { useInbox } from "./useInbox";
import { useAsk } from "./useAsk";
import { useInterface } from "./useInterface";
import { colorOf } from "../worktreeColors";
import { useNarrow } from "./useNarrow";
import { useWorktrees } from "./useReview";
import { useReviewSession } from "./useReviewNotes";
import { useStable } from "./useStable";
import { isGitKey } from "./useStepKeys";
import { useTerminals } from "./useTerminals";
import { ownTrail, placeLabel, worktreeId } from "./worktrees";
import { t } from "../language";

export interface RightLayout {
  panel: RightPanel;
  width: number;
  isOpen: boolean;
}

export const START_SHELL: ShellLayout = { ...DEFAULT_SHELL_LAYOUT, width: 248 };
export const START_RIGHT: RightLayout = { panel: "changes", width: 300, isOpen: true };
const KEPT_FOLDERS = 20;
const RIGHT_MIN = 220;
const RIGHT_MAX = 560;
const RIGHT_CLOSE = 140;
const RIGHT_STEP = 16;
const ROOT = ".";
const NO_HITS: ExactHit[] = [];

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null && !Array.isArray(value);
const isDiffMode = (value: unknown): value is DiffMode => value === "inline" || value === "split";
export const isShellLayout = (value: unknown): value is ShellLayout => {
  const layout = value as ShellLayout | null;
  return typeof layout?.width === "number" && layout.width >= 150 && layout.width <= 300 && typeof layout.collapsed === "boolean";
};
export const isRightLayout = (value: unknown): value is RightLayout => {
  const layout = value as RightLayout | null;
  return typeof layout?.width === "number" && layout.width >= RIGHT_MIN && layout.width <= RIGHT_MAX && layout.panel in RIGHT_PANELS && typeof layout.isOpen === "boolean";
};

interface WorkspaceProps {
  store: InterfaceStore;
  folder: OpenedFolder | undefined;
  failure: Failure | undefined;
  agents: Agents;
  theme: string;
  codeSize: number;
  searchToggles: Record<SearchToggle, boolean>;
  isShown: boolean;
  commands: Command[];
  onCommand: (id: string) => void;
  onShow: () => void;
  onOpenFolder: () => void;
  onAgentSettings: () => void;
  onModelSettings: () => void;
  modelServer: string;
  usesHarness: boolean;
  askLimits: AskLimits | { problem: string };
  onRead: (meta: Meta) => void;
}

export function Workspace({ store, folder, failure, agents, theme, codeSize, searchToggles, isShown, commands, onCommand, onShow, onOpenFolder, onAgentSettings, onModelSettings, modelServer, usesHarness, askLimits, onRead }: WorkspaceProps) {
  const root = folder?.path;
  const [saved, setSaved] = useInterface(store, "workspaces", {}, isRecord);
  const isNarrow = useNarrow();
  const [shell, setShell] = useInterface(store, "shell-layout", START_SHELL, isShellLayout);
  const [dock, setDock] = useInterface(store, "terminal-dock", START_DOCK, isDockLayout);
  const [right, setRight] = useInterface(store, "right-bar", START_RIGHT, isRightLayout);
  const [diffMode, setDiffMode] = useInterface<DiffMode>(store, "diff-mode", "inline", isDiffMode);
  const kept = root === undefined ? undefined : saved[root];
  const state = useMemo(() => (isWorkspaceState(kept) ? kept : EMPTY_WORKSPACE), [kept]);
  const { centre } = state;
  const update = useStable((change: (state: WorkspaceState) => WorkspaceState) => {
    if (root === undefined) return;
    setSaved((all) => {
      const { [root]: before, ...others } = all;
      const current = isWorkspaceState(before) ? before : EMPTY_WORKSPACE;
      const next = change(current);
      return next === current ? all : { ...Object.fromEntries(Object.entries(others).slice(1 - KEPT_FOLDERS)), [root]: next };
    });
  });
  const arrange = (change: (centre: Centre) => Centre) => update((current) => ({ ...current, centre: change(current.centre) }));

  const list = useWorktrees(root);
  const choices = list.data?.worktrees ?? [];
  const isKnown = state.worktree !== undefined && (list.isBusy || choices.some(({ id }) => id === state.worktree));
  const selected = isKnown ? state.worktree : firstChoice(choices);
  const place = selected ?? ROOT;
  const choice = choices.find(({ id }) => id !== null && id === selected);
  const sessions = agents.sessions ?? [];
  const here = choice ? sessions.filter((session) => session.worktree === choice.path) : [];

  const review = useReviewSession(root);
  const [seen, setSeen] = useState<Record<string, string | undefined>>({});
  const [shelf] = useState(() => new ReviewShelf());
  const terminals = useTerminals({ root, state, update, theme, fontSize: codeSize });
  const panel = terminals.at(panelSet(place), place);
  const [output, setOutput] = useState<number>();
  const [focusTurn, setFocusTurn] = useState(0);
  const [searchTurn, setSearchTurn] = useState(0);
  const [fileTurn, setFileTurn] = useState(0);
  const [lines, setLines] = useState<Record<string, LineGoal>>({});
  const [goals, setGoals] = useState<Record<string, FileGoal>>({});
  const [pastTitles, setPastTitles] = useState<ReadonlyMap<string, string>>(new Map());
  const [creating, setCreating] = useState<{ worktree: WorktreeChoice & { id: string }; anchor?: DOMRect }>();
  const [request, setRequest] = useState<{ root: string; draft: Request }>();
  const [sendRequest] = useState(() => createRequestSender(listAgentSessions, pasteTerminal, writeTerminal));
  const [records, setRecords] = useState<Record<string, Record<string, ReviewProgress>>>({});
  const reviews = records[root ?? ""] ?? {};
  const record = (path: string, progress: ReviewProgress) => {
    if (root === undefined) return;
    setRecords((all) => ({ ...all, [root]: { ...all[root], [path]: recordReview(all[root]?.[path], progress) } }));
  };
  const compose = (draft: Request) => {
    if (root === undefined) return;
    onShow();
    setContextFailure(undefined);
    setRequest({ root, draft });
  };
  const deliver = async (session: AgentSession, text: string) => {
    if (!request || request.root !== root) throw new Error("Workspace changed");
    const { handoff } = request.draft;
    if (handoff) {
      const [live, installed, current] = await Promise.all([
        listAgentSessions(), listConfiguredAgents(), readHandoff(handoff.treeId, handoff.snapshot.document.task.id),
      ]);
      verifyHandoff(request.draft, session, current, live, installed.agents);
    }
    const result = await sendRequest(session, text);
    if (!handoff || result === "manual") pickSession(session);
    return result;
  };
  const [contextFailure, setContextFailure] = useState<string>();
  const frame = useRef<HTMLDivElement>(null);
  const middle = useRef<HTMLDivElement>(null);
  const shown = activeTab(centre);
  const [includedByTab, setIncludedByTab] = useState<Record<string, number[]>>({});
  const diffGroup = shown?.kind === "agent" && shown.worktree === place ? diffSources(shown.session, place, sessions, choices) : undefined;
  const groupKey = JSON.stringify([root, diffGroup?.active.id, place]);
  const [git, setGit] = useState<GitGoal>();
  const gitTree = git && choices.find(({ id, kind }) => id === git.worktree && kind !== "folder");
  const gitSources = git && gitTree ? sessions.filter(({ worktree }) => worktree === gitTree.path).flatMap(({ id }) => diffSources(id, git.worktree, sessions, choices)?.active ?? []) : [];
  const toggleGit = () => setGit(git ? undefined : { worktree: place, scope: diffGroup?.active.id });
  const tabs = useMemo(() => tabsOf(centre), [centre]);

  const show = useStable((tab: WorkTab) => {
    onShow();
    update((current) => ({ ...current, worktree: tab.kind === "history" && !choices.some(({ id }) => id === tab.worktree) ? current.worktree : tab.worktree, centre: openTab(current.centre, tab) }));
  });
  const pickWorktree = useStable((id: string) => show({ kind: "diff", worktree: id }));
  const idAt = (worktree: string) => choices.find(({ path, id }) => id !== null && path === worktree)?.id ?? worktreeId(root ?? "", worktree);
  const idOf = (session: AgentSession) => idAt(session.worktree);
  const pickSession = (session: AgentSession) => show({ kind: "agent", session: session.id, worktree: idOf(session) });
  const inbox = useInbox((item) => document.hasFocus() && isShown && shown?.kind === "agent" && shown.session === item.session);
  const openInboxItem = (item: InboxItem) => {
    if (item.kind === "release") {
      setContextFailure(undefined);
      void openRelease().then(
        () => inbox.markRead([item.id]),
        (reason: unknown) => setContextFailure(failureReason(reason)),
      );
      return;
    }
    void inbox.markRead(item.read ? [] : [item.id]);
    const session = sessions.find(({ id }) => id === item.session);
    if (session) return pickSession(session);
    const tree = choices.find(({ path }) => path === item.worktree)?.id;
    if (tree) pickWorktree(tree);
  };
  const openPast = (session: PastSession, isPinned: boolean) => {
    setPastTitles((titles) => new Map([...titles, [session.id, session.title]]));
    show({ kind: "history", session: session.id, worktree: idAt(session.worktree ?? session.folder), isPreview: !isPinned });
  };
  const openChange = useStable((path: string, file: string) => {
    const worktree = idAt(path);
    setGoals((all) => ({ ...all, [worktree]: { path: file } }));
    pickWorktree(worktree);
  });
  const dropGoal = useStable((worktree: string) => setGoals(({ [worktree]: _, ...all }) => all));
  const showRight = useStable((id: RightPanel) => {
    onShow();
    setRight((layout) => ({ ...layout, panel: id, isOpen: true }));
    if (id === "search") setSearchTurn((turn) => turn + 1);
    if (id === "ask") setAskTurn((turn) => turn + 1);
  });
  const toggleRight = (id: RightPanel) => (right.isOpen && right.panel === id && isShown ? setRight({ ...right, isOpen: false }) : showRight(id));
  const openFile = useStable((worktree: string, path: string, line?: number, citation?: AskCitation) => {
    const full = pathIn(worktree, path);
    setLines((all) => ({ ...all, [fileSourceKey(root, worktree, full)]: { line: line ?? 1, citation } }));
    show({ kind: "file", path: full, worktree });
  });
  const openHead = useStable((worktree: string, path: string) => show({ kind: "file", path: pathIn(worktree, path), worktree, revision: "HEAD" }));
  const [fileGoal, setFileGoal] = useState<TreeGoal>();
  const showInFiles = useStable((worktree: string, path: string) => {
    if (worktree !== place) pickWorktree(worktree);
    setFileGoal({ worktree, path });
    showRight("files");
  });
  const copyPath = useStable((worktree: string, path: string, isRelative: boolean) => {
    const folderPath = choices.find(({ id }) => id === worktree)?.path ?? root ?? "";
    void copyText(isRelative ? path : `${folderPath}/${path}`).catch((error: unknown) => setContextFailure(error instanceof Error ? error.message : String(error)));
  });
  const places = { onOpenFile: openFile, onOpenHead: openHead, onShowInFiles: showInFiles, onCopyPath: copyPath };
  const openHit = useStable((path: string, owner: string) => {
    setLines(({ [fileSourceKey(root, owner, path)]: _, ...all }) => all);
    show({ kind: "file", path, worktree: owner, isPreview: true });
  });
  const showComments = useStable(() => showRight("comments"));
  const [askTurn, setAskTurn] = useState(0);
  const asking = useAsk(root, place, modelServer, usesHarness, askLimits);
  const search = useCodeSearch(root, list, searchToggles, onRead, openHit);
  const attach = (worktree: string, label: string, first: number, lines: string[], from?: Partial<Pick<ContextAttachment, "file" | "isWhole">>) => {
    const source = choices.find(({ id }) => id === worktree)?.path ?? (worktree === ROOT ? root : undefined);
    if (source === undefined) return setContextFailure(t("worktreeWorktreeNoLongerExists", { worktree }));
    compose({ worktree: source, instruction: "", attachments: [{ worktree: source, label, first, lines, ...from }] });
  };
  const terminalContext = (worktree: string) => (text: string) => attach(worktree, "Terminal selection", 1, text.split("\n"));

  const statusOf = (worktree: string | undefined) => {
    const path = choices.find(({ id }) => id !== null && id === worktree)?.path;
    return agents.branches.find((status) => status.worktree === path);
  };
  const isFolderAt = (worktree: string | undefined) => choices.some(({ id, kind }) => id !== null && id === worktree && kind === "folder");
  const folderChanges = (worktree: string) => {
    const item = choices.find(({ id }) => id === worktree);
    if (!item) return null;
    const inside = sessions.filter((session) => session.worktree === item.path);
    const since = inside.length === 0 ? undefined : Math.min(...inside.map(({ started_at }) => started_at));
    return <FolderChanges name={branchOf(worktree)} worktree={worktree} sessions={inside} since={since} onOpen={(file) => openFile(worktree, file)} />;
  };
  const viewed = shown?.kind === "diff" && shown.worktree === selected ? shown.branch : undefined;
  const showDiff = () => show({ kind: "diff", worktree: place, ...(viewed === undefined ? {} : { branch: viewed }) });
  const pickBranch = (branch: string) => (statusOf(place)?.current?.branch === branch ? pickWorktree(place) : show({ kind: "diff", worktree: place, branch }));
  const [modes, setModes] = useState<Record<string, CompareMode>>({});
  const compare = useStable((key: string, mode: CompareMode) => setModes((all) => ({ ...all, [key]: mode })));
  const modeOf = (worktree: string | undefined, branch?: string) => usableMode(modes[reviewKey(worktree ?? "", branch)], (statusOf(worktree)?.start ?? null) !== null, branch);

  const openReview = (path: string) => {
    const worktree = idAt(path);
    pickWorktree(worktree);
    compare(reviewKey(worktree), "against_base");
    showComments();
  };
  const awaitingReview = reviewItems(sessions.filter((session) => choices.some(({ id, path }) => id !== null && path === session.worktree)), agents.branches, reviews);

  const refreshAll = useStable(() => {
    list.reload();
    setFileTurn((turn) => turn + 1);
  });
  const sessionSignature = sessions.map(({ id, state: now }) => `${id}:${now}`).join();
  const lastSessionSignature = useRef(sessionSignature);
  useEffect(() => {
    if (lastSessionSignature.current === sessionSignature) return;
    lastSessionSignature.current = sessionSignature;
    refreshAll();
  }, [sessionSignature]);
  const branchSignature = agents.branches.map((status) => worktreeRevision(status)).join();
  const lastBranchSignature = useRef(branchSignature);
  useEffect(() => {
    if (lastBranchSignature.current === branchSignature) return;
    lastBranchSignature.current = branchSignature;
    setFileTurn((turn) => turn + 1);
  }, [branchSignature]);
  useEffect(() => {
    window.addEventListener("focus", refreshAll);
    return () => window.removeEventListener("focus", refreshAll);
  }, []);
  useEffect(() => {
    if (root === undefined) return;
    let isCurrent = true;
    void listTerminals().then(
      (running) => isCurrent && update((current) => withRunning(current, running)),
      (reason: unknown) => isCurrent && setContextFailure(failureReason(reason)),
    );
    return () => { isCurrent = false; };
  }, [root]);
  useEffect(() => update((current) => withPast(current, new Set(pastTitles.keys()))), [root]);
  useEffect(() => {
    if (!agents.sessions || !list.data || root === undefined) return;
    const placesOf = (session: AgentSession) => [idOf(session), worktreeId(root, session.worktree)];
    const places = new Map(agents.sessions.map((session) => [session.id, placesOf(session)]));
    update((current) => withAgents(current, places, commandPlaces(agents.sessions!, placesOf)));
  }, [agents.sessions, list.data, root]);

  const askAgent = (worktree = choice, anchor?: HTMLElement) => {
    if (creating || !worktree || worktree.id === null) return;
    onShow();
    const target = anchor ?? frame.current?.querySelector<HTMLElement>(`[data-new-agent="${CSS.escape(worktree.id)}"]`);
    const rect = target?.getBoundingClientRect();
    setCreating({ worktree: { ...worktree, id: worktree.id }, anchor: rect && rect.width > 0 ? rect : undefined });
  };
  const created = async (session: AgentSession) => {
    await agents.refresh();
    list.reload();
    pickSession(session);
  };

  const newTerminal = () => {
    onShow();
    setOutput(undefined);
    panel.open();
    setDock(unfolded);
    setFocusTurn((turn) => turn + 1);
  };
  const toggleDock = () => {
    const isOpen = dock.view === "open" || dock.view === "maximized";
    if (isShown && isOpen) return setDock({ ...dock, view: panel.tabs.tabs.length + here.length > 0 ? "folded" : "hidden" });
    if (panel.tabs.tabs.length === 0 && root !== undefined) return newTerminal();
    onShow();
    setDock(unfolded);
    setFocusTurn((turn) => turn + 1);
  };
  const split = (group: string, direction: SplitDirection) => arrange((current) => splitGroup(selectGroup(current, group), direction, crypto.randomUUID()));
  const close = (tab: WorkTab) => arrange((current) => closeTab(current, tabKey(tab)));
  const closeCurrent = () => arrange((current) => (shown ? closeTab(current, tabKey(shown)) : closeGroup(current, current.active)));
  const closeTerminal = (tab: WorkTab) => (tab.kind === "terminal" ? terminals.at(centreSet(tab.id), tab.worktree).closeTab(tab.id) : close(tab));

  const own: (Command & { run: () => void; isOff?: boolean })[] = [
    { id: "ws:review", label: t("diffNeedsReview"), group: "Workspace", icon: <DiffIcon />, run: () => openReview(awaitingReview[0]!.session.worktree), isOff: awaitingReview.length === 0 },
    { id: "ws:request", label: t("assignTaskWithContext"), group: "Workspace", icon: <AgentIcon />, run: () => choice && compose({ worktree: choice.path, instruction: "", attachments: [] }), isOff: !choice },
    { id: "ws:agent", label: t("newAgentSession"), group: "Workspace", icon: <PlusIcon />, shortcut: "⌘N", run: () => askAgent(), isOff: !choice },
    { id: "ws:terminal", label: t("newTerminal"), group: "Workspace", icon: <TerminalIcon />, shortcut: "⌃⇧`", run: newTerminal, isOff: !folder },
    { id: "ws:git", label: t("worktreeGit"), group: "Workspace", icon: <CommitIcon />, shortcut: "⌃⇧G", run: toggleGit, isOff: !choice || choice.kind === "folder" },
    { id: "ws:diff", label: t("worktreeDiff"), group: "Workspace", icon: <DiffIcon />, run: () => pickWorktree(place), isOff: !choice },
    ...(Object.keys(RIGHT_PANELS) as RightPanel[]).map((id) => ({ id: `ws:${id}`, label: RIGHT_PANELS[id].title, group: t("rightPanel"), icon: RIGHT_PANELS[id].icon, shortcut: RIGHT_PANELS[id].shortcut, run: () => showRight(id) })),
    { id: "ws:reload", label: t("reloadWorktrees"), group: "Workspace", icon: <RefreshIcon />, run: refreshAll, isOff: !folder },
    { id: "ws:raise", label: t("moveTerminalToCenter"), group: "Terminal", icon: <ToCentreIcon />, run: () => panel.tabs.current && update((current) => terminalToCentre(current, place, panel.tabs.current!)), isOff: !panel.tabs.current },
    { id: "ws:lower", label: t("moveTerminalToBottomPanel"), group: "Terminal", icon: <ToPanelIcon />, run: () => shown?.kind === "terminal" && lower(shown.id), isOff: shown?.kind !== "terminal" },
    { id: "ws:split-row", label: t("splitTabGroupRight"), group: t("layout"), icon: <SplitRightIcon />, shortcut: "⌘\\", run: () => split(centre.active, "row"), isOff: !folder },
    { id: "ws:split-column", label: t("splitTabGroupDown"), group: t("layout"), icon: <SplitDownIcon />, shortcut: "⇧⌘\\", run: () => split(centre.active, "column"), isOff: !folder },
    { id: "ws:left", label: shell.collapsed ? t("showSidebar") : t("hideSidebar"), group: t("layout"), icon: <SidebarIcon />, shortcut: "⌘B", run: () => setShell({ ...shell, collapsed: !shell.collapsed }) },
    { id: "ws:dock", label: t("toggleBottomPanel"), group: t("layout"), icon: <TerminalIcon />, shortcut: "⌃`", run: toggleDock, isOff: !folder },
    { id: "ws:right", label: right.isOpen ? t("hideRightPanel") : t("showRightPanel"), group: t("layout"), icon: <RightBarIcon />, shortcut: "⌥⌘B", run: () => setRight({ ...right, isOpen: !right.isOpen }) },
  ];
  const usable = own.filter((command) => !command.isOff);
  const run = (id: string) => {
    const command = usable.find((item) => item.id === id);
    if (!command) return onCommand(id);
    onShow();
    command.run();
  };
  const lower = (id: string) => {
    update((current) => terminalToPanel(current, id));
    setOutput(undefined);
    setDock(unfolded);
  };

  const onKey = useStable((event: KeyboardEvent) => {
    const isCommand = event.metaKey && !event.ctrlKey;
    const byCode: Record<string, string> = { KeyE: "ws:files", KeyF: "ws:search", KeyR: "ws:changes", KeyM: "ws:comments" };
    let id: string | undefined;
    if (event.ctrlKey && !event.metaKey && !event.altKey && event.code === "Backquote") id = event.shiftKey ? "ws:terminal" : "ws:dock";
    else if (isGitKey(event)) id = "ws:git";
    else if (event.metaKey && event.ctrlKey && event.code === "KeyI") id = "ws:ask";
    else if (isCommand && event.altKey && event.code === "KeyB") id = "ws:right";
    else if (isCommand && event.shiftKey && !event.altKey && byCode[event.code]) id = byCode[event.code];
    else if (isCommand && !event.altKey && event.code === "Backslash") id = event.shiftKey ? "ws:split-column" : "ws:split-row";
    else if (isCommand && !event.altKey && !event.shiftKey && event.code === "KeyN") id = "ws:agent";
    else if (isCommand && !event.altKey && !event.shiftKey && event.code === "KeyW" && isShown) {
      event.preventDefault();
      return closeCurrent();
    }
    if (id === undefined) return;
    event.preventDefault();
    const wanted = id.slice(3);
    if (wanted in RIGHT_PANELS) toggleRight(wanted as RightPanel);
    else run(id);
  });
  useEffect(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const branchOf = (worktree: string) => {
    const found = choices.find(({ id }) => id === worktree);
    return found ? branchName(found) : (worktree === ROOT ? (folder?.name ?? "") : worktree.split("/").at(-1)!);
  };
  const branchHere = (session: ShownAgent) => choices.find(({ path }) => path === session.worktree)?.branch ?? session.branch;
  const tipOf = (session: ShownAgent) => {
    const status = ownTrail(session, sessions, agents.branches);
    return status && hasMoved(status) ? trailText(status) : branchHere(session);
  };
  const commandAt = (terminal: number) => sessions.flatMap((session) => commandsOf(session).map((command) => ({ session, command }))).find(({ command }) => command.terminal === terminal);
  const treeOrder = choices.flatMap(({ id }) => (id === null ? [] : [id]));
  const face = (tab: WorkTab): TabFace => ({ ...faceOf(tab), group: { key: tab.worktree, label: branchOf(tab.worktree).split("/").at(-1)!, tip: branchOf(tab.worktree), color: colorOf(tab.worktree, treeOrder) } });
  const faceOf = (tab: WorkTab): TabFace => {
    if (tab.kind === "diff" && tab.branch !== undefined) return { icon: <DiffIcon />, name: tab.branch, tip: `Diff ${tab.branch}` };
    if (tab.kind === "diff" && isFolderAt(tab.worktree)) return { icon: <FolderIcon />, name: branchOf(tab.worktree), groupedName: t("changedFilesWorkspace"), tip: t("changedFilesInBranch", { branch: branchOf(tab.worktree) }) };
    if (tab.kind === "diff") return { icon: <DiffIcon />, name: branchOf(tab.worktree), groupedName: "Diff", tip: `Diff ${branchOf(tab.worktree)}` };
    if (tab.kind === "file") {
      const { name, folder: inside } = placeLabel(tab.worktree, tab.path);
      return { icon: <FileIcon path={tab.path} />, name: tab.revision ? `${name} (${tab.revision})` : name, tip: [branchOf(tab.worktree), [inside, name].filter(Boolean).join("/")].join("\n") };
    }
    if (tab.kind === "history") {
      const title = pastTitles.get(tab.session) || t("pastSessions");
      return { icon: <ClockIcon />, name: title, tip: title };
    }
    if (tab.kind === "agent") {
      const session = sessions.find(({ id }) => id === tab.session);
      if (session?.resumed_title) return { icon: <AgentFace session={session} />, name: `${session.name}: ${session.resumed_title}`, tip: t("continueTitleDetails", { title: session.resumed_title, details: tipOf(session) }) };
      return session ? { icon: <AgentFace session={session} />, name: session.name, detail: branchOf(tab.worktree).split("/").at(-1), tip: tipOf(session) } : { icon: <AgentBrandIcon family={null} />, name: "agent" };
    }
    if (tab.kind === "command") {
      const command = commandAt(tab.terminal)?.command;
      return { icon: command ? <CommandState command={command} /> : <TerminalIcon />, name: command ? commandName(command.kind) : t("commandWorkspace"), detail: branchOf(tab.worktree).split("/").at(-1), tip: command && `${commandName(command.kind)} ${commandText(command)}` };
    }
    const pane = terminals.at(centreSet(tab.id), tab.worktree).active;
    return { icon: <TerminalIcon />, name: (pane && terminals.session(pane)?.snapshot().process) || "terminal", detail: branchOf(tab.worktree).split("/").at(-1) };
  };
  const body = (tab: WorkTab, isCurrent: boolean): ReactNode => {
    if (tab.kind === "diff" && isFolderAt(tab.worktree)) return folderChanges(tab.worktree);
    if (tab.kind === "diff") return <DiffTab key={tabKey(tab)} shelf={shelf} worktree={tab.worktree} branch={tab.branch} mode={diffMode} onMode={setDiffMode} onComments={showComments} onOpenFile={openFile} />;
    if (tab.kind === "file") {
      const source = fileSourceKey(root, tab.worktree, tab.revision ? `${tab.revision}:${tab.path}` : tab.path);
      return <FileTab key={source} revision={tab.revision} path={tab.path} worktree={tab.worktree} goal={lines[source]} version={`${search.meta?.request_id}:${fileTurn}`} hits={tab.revision ? NO_HITS : search.hits} current={search.current} step={search.step} mode={diffMode} onMode={setDiffMode} onContext={(first, lines, isWhole) => attach(tab.worktree, nameIn(tab.worktree, tab.path), first, lines, tab.revision ? undefined : { file: tab.path, ...(isWhole && { isWhole }) })} />;
    }
    if (tab.kind === "terminal") return <CentreTerminal key={tab.id} terminals={terminals.at(centreSet(tab.id), tab.worktree)} isCurrent={isCurrent && isShown} onLower={() => lower(tab.id)} onContext={terminalContext(tab.worktree)} />;
    if (tab.kind === "history") return pastTitles.has(tab.session) ? <HistoryTab key={tab.session} id={tab.session} agents={agents} onResumed={created} onOpen={pickSession} onSettings={onAgentSettings} /> : null;
    if (tab.kind === "command") {
      const found = commandAt(tab.terminal);
      return found ? <CommandTab key={tab.terminal} command={found.command} terminal={agents.commandTerminal(tab.terminal, found.session.worktree)} isCurrent={isCurrent && isShown} onChanged={agents.refresh} /> : null;
    }
    const session = sessions.find(({ id }) => id === tab.session);
    if (!session) return null;
    const removed = async () => {
      await agents.refresh();
      update((current) => withoutWorktree(current, tab.worktree));
      list.reload();
    };
    const tree = choices.find((item) => item.kind === "git" && item.path === session.worktree);
    const handoff = tree?.id != null && supportsHandoff(session) ? { treeId: tree.id, status: statusOf(tree.id), choices, refreshTrees: list.reload, onOpen: pickWorktree, onCompose: compose } : undefined;
    return <AgentTab handoff={handoff} key={session.id} session={session} trail={ownTrail(session, sessions, agents.branches)} branch={branchHere(session)} terminal={session.has_started ? agents.terminal(session) : undefined} setup={!session.has_started && session.setup ? agents.commandTerminal(session.setup.terminal, session.worktree) : undefined} isCurrent={isCurrent && isShown} onCommand={(terminal) => show({ kind: "command", terminal, worktree: tab.worktree })} onChanged={agents.refresh} onRemoved={removed} onRequest={(text) => compose({ worktree: session.worktree, instruction: "", attachments: text ? [{ worktree: session.worktree, label: `Terminal ${session.name}`, first: 1, lines: text.split("\n") }] : [] })} onReview={() => openReview(session.worktree)} />;
  };

  const contextMenu = useContextMenu();
  const menuIcons: Record<string, ReactNode> = {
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
  const itemsOf = (specs: MenuSpec[]): MenuItem[] => specs.map((spec) => ({ ...spec, icon: menuIcons[spec.id] }));
  const reportContextFailure = (error: unknown) => setContextFailure(error instanceof Error ? error.message : String(error));
  const copy = (text: string) => void copyText(text).catch(reportContextFailure);
  const closeAll = (tab: WorkTab, scope: CloseScope) => tabsToClose(centre, tabKey(tab), scope).forEach(closeTerminal);
  const openTabMenu = (event: MouseEvent, tab: WorkTab) => {
    const key = tabKey(tab);
    const owned = centre.groups[groupOf(centre, key) ?? centre.active]!.tabs;
    const at = owned.findIndex((item) => tabKey(item) === key);
    const session = tab.kind === "agent" ? sessions.find(({ id }) => id === tab.session) : undefined;
    const command = tab.kind === "command" ? commandAt(tab.terminal)?.command : undefined;
    const specs = tabMenu({ kind: tab.kind, isPreview: tab.kind === "file" && tab.isPreview === true, hasOthers: owned.length > 1, hasRight: at < owned.length - 1, isRunning: command ? command.state === "running" : session !== undefined && isActive(session) });
    const treePath = choices.find(({ id }) => id === tab.worktree)?.path ?? root ?? tab.worktree;
    contextMenu.open(event, `Tab ${face(tab).name}`, itemsOf(specs), (id) => {
      if (id === "close") closeTerminal(tab);
      else if (id === "close-others") closeAll(tab, "others");
      else if (id === "close-right") closeAll(tab, "right");
      else if (id === "close-tree") closeAll(tab, "tree");
      else if (id === "split-row" || id === "split-column") arrange((current) => splitGroup(selectTab(current, key), id === "split-row" ? "row" : "column", crypto.randomUUID()));
      else if (id === "keep" && tab.kind === "file") show({ ...tab, isPreview: false });
      else if (id === "copy-path") copy(tab.kind === "file" ? tab.path : treePath);
      else if (id === "copy-relative" && tab.kind === "file") {
        const { folder: inside, name } = placeLabel(tab.worktree, tab.path);
        copy([inside, name].filter(Boolean).join("/"));
      } else if (id === "copy-branch") copy(session?.branch ?? branchOf(tab.worktree));
      else if (id === "stop" && command) void stopWorktreeCommand(command.terminal).then(() => agents.refresh()).catch(reportContextFailure);
      else if (id === "stop" && session) void stopAgentSession(session.id).then(() => agents.refresh()).catch(reportContextFailure);
      else if (id === "lower" && tab.kind === "terminal") lower(tab.id);
    });
  };
  const openRunMenu = (event: MouseEvent, tab: WorkTab, fold: { isFolded: boolean; toggle: () => void }) => {
    const choice = choices.find(({ id }) => id === tab.worktree);
    const specs: MenuSpec[] = [{ id: fold.isFolded ? "unfold" : "fold", label: fold.isFolded ? t("expandGroup") : t("collapseGroup") }, { id: "agent", label: t("newAgentSessionInThisWorktree"), badge: "⌘N", disabled: !choice, tip: choice ? undefined : t("worktreeIsNoLongerAvailable") }, { id: "close-tree", label: t("closeTabsOfThisWorktreeWorkspace"), startsGroup: true }];
    contextMenu.open(event, t("groupName", { name: branchOf(tab.worktree) }), itemsOf(specs), (id) => {
      if (id === "fold" || id === "unfold") fold.toggle();
      else if (id === "agent" && choice) askAgent(choice);
      else if (id === "close-tree") closeAll(tab, "tree");
    });
  };
  const openTreeMenu = (event: MouseEvent, worktree: WorktreeChoice) => {
    if (worktree.id === null) return;
    const id = worktree.id;
    const anchor = event.currentTarget as HTMLElement;
    contextMenu.open(event, branchName(worktree), itemsOf(treeMenu({ hasTabs: tabs.some((tab) => tab.worktree === id), hasBranch: worktree.branch !== null })), (picked) => {
      if (picked === "agent") askAgent(worktree, anchor);
      else if (picked === "diff") pickWorktree(id);
      else if (picked === "copy-path") copy(worktree.path);
      else if (picked === "copy-branch" && worktree.branch) copy(worktree.branch);
      else if (picked === "close-tree") tabs.filter((tab) => tab.worktree === id).forEach(closeTerminal);
    });
  };
  const openSessionMenu = (event: MouseEvent, session: ShownAgent) => {
    contextMenu.open(event, session.name, itemsOf(sessionMenu({ isRunning: isActive(session) })), (picked) => {
      if (picked === "open") pickSession(session);
      else if (picked === "stop") void stopAgentSession(session.id).then(() => agents.refresh()).catch(reportContextFailure);
      else if (picked === "forget") void forgetAgentSession(session.id).then(() => agents.refresh()).catch(reportContextFailure);
      else if (picked === "copy-branch") copy(session.branch);
      else if (picked === "copy-path") copy(session.worktree);
    });
  };

  const welcome = (
    <div className="ws-welcome">
      <FlowMark size="large" />
      {failure && <FailureNotice title={t("cannotOpenTheFolder")} failure={failure} />}
      {folder && (
        <>
          <Button icon={<AgentIcon />} variant="primary" shortcutLabel="⌘N" disabled={!choice} onClick={() => askAgent()}>
            {t("newAgentSession")}
          </Button>
          <Button icon={<CodeSearchIcon />} shortcutLabel="⇧⌘F" onClick={() => showRight("search")}>
            {t("codeSearch")}
          </Button>
          <Button icon={<TerminalIcon />} shortcutLabel="⌃⇧`" onClick={newTerminal}>
            {t("newTerminal")}
          </Button>
        </>
      )}
      <Button icon={<FolderIcon />} variant={folder ? "secondary" : "primary"} shortcutLabel="⌘O" onClick={onOpenFolder}>
        {t("openFolder")}
      </Button>
      <Button icon={<SearchIcon />} shortcutLabel="⌘P" onClick={() => frame.current?.querySelector<HTMLElement>(".fl-palette-trigger")?.click()}>
        {t("goTo")}
      </Button>
    </div>
  );

  const reviewed = new Map<string, { worktree: string | undefined; branch?: string }>([[reviewKey(selected ?? ""), { worktree: selected }]]);
  for (const tab of tabs) if (tab.kind === "diff") reviewed.set(reviewKey(tab.worktree, tab.branch), tab);
  const current = statusOf(selected);
  const listed = current ? listedBranches(current) : { passed: [], others: [] };
  const resizeRight = (width: number) => setRight(width < RIGHT_CLOSE ? { ...right, isOpen: false } : { ...right, isOpen: true, width: clamp(width, RIGHT_MIN, RIGHT_MAX) });
  const comments = review.notesOf(notesKey(reviewKey(selected ?? "", viewed), modeOf(selected, viewed))).comments.length;

  const gitView = { modelServer, mode: diffMode, onMode: setDiffMode, ...places, notes: review, agents: sessions, onCompose: (request: Request) => { setGit(undefined); compose(request); }, onNewAgent: (worktree: string) => { const tree = choices.find(({ id }) => id === worktree); if (tree) askAgent(tree); }, seen, onSeen: (key: string, mark: string | undefined) => setSeen((all) => ({ ...all, [key]: mark })) };
  const treeChanges = () => isFolderAt(selected) ? folderChanges(selected!) : <ChangesPanel branches={listed} onBranch={pickBranch} onOpen={showDiff} onGit={setGit} hasGitButton={!diffGroup} view={gitView} />;
  return (
    <div ref={frame} className="ws-view">
      {folder &&
        [...reviewed].map(([key, { worktree, branch }]) => (
          <ReviewKeeper
            key={key}
            shelf={shelf}
            worktree={worktree}
            branch={branch}
            mode={modeOf(worktree, branch)}
            hasStart={(statusOf(worktree)?.start ?? null) !== null}
            version={branch === undefined ? worktreeRevision(statusOf(worktree)) : versionOf(statusOf(worktree), branch)}
            onMode={compare}
            goal={branch === undefined ? goals[worktree ?? ""] : undefined}
            onGoal={dropGoal}
            session={review}
            list={list}
            onWorktree={pickWorktree}
          />
        ))}
      <AppShell
        layout={isNarrow ? { ...shell, collapsed: true } : shell}
        onLayoutChange={setShell}
        separatorLabel={t("sidebarWidth")}
        sidebar={
          <Sidebar label={t("worktreesAndAgents")} toggleShortcut="⌘B" collapsed={isNarrow || shell.collapsed} toggleLabel={t("toggleSidebar")} onToggle={() => setShell({ ...shell, collapsed: !shell.collapsed })}>
            <QuickOpen
              root={root}
              commands={[...usable.map(({ run: _run, isOff: _isOff, ...command }) => command), ...commands]}
              tabs={tabs}
              current={shown}
              face={face}
              isWaiting={(tab) => tab.kind === "agent" && sessions.some(({ id, state: now }) => id === tab.session && now === "waiting")}
              list={list}
              place={place}
              onCommand={run}
              onTab={show}
              onWorktree={pickWorktree}
              onFile={openFile}
            />
            {folder && <RenderBoundary area={t("worktreesAndAgents")}><SidebarLists reviews={awaitingReview} root={root} shownPast={shown?.kind === "history" ? shown.session : undefined} onPast={openPast} onChange={openChange} list={list} failure={agents.failure} sessions={sessions} branches={agents.branches} selected={selected} shownSession={shown?.kind === "agent" ? shown.session : undefined} onWorktree={pickWorktree} onReview={openReview} onSession={(session: ShownAgent) => pickSession(session)} onNewAgent={askAgent} onTreeMenu={openTreeMenu} onSessionMenu={openSessionMenu} /></RenderBoundary>}
          </Sidebar>
        }
      >
        <div ref={middle} className="ws-middle" data-right={right.isOpen || undefined} style={{ "--ws-right": `${right.width}px` } as CSSProperties}>
          <div className="ws-centre" data-dock={dock.view}>
            <TabGroups
              centre={centre}
              face={face}
              body={body}
              empty={welcome}
              onFocusGroup={(group) => arrange((current) => selectGroup(current, group))}
              onSelect={show}
              onPin={(tab) => isPassing(tab) && show({ ...tab, isPreview: false })}
              onClose={closeTerminal}
              onCloseGroup={(group) => arrange((current) => closeGroup(current, group))}
              onSplit={split}
              onMove={(key, group, index) => arrange((current) => moveTab(current, key, group, index))}
              onMoveToSide={(key, group, side) => arrange((current) => moveToSide(current, key, group, side, crypto.randomUUID()))}
              onResize={(path, ratio) => arrange((current) => resizeGroups(current, path, ratio))}
              onTabMenu={openTabMenu}
              onRunMenu={openRunMenu}
            />
            {folder && dock.view !== "hidden" && (
              <RenderBoundary key={place} area="Terminal">
                <TerminalDock
                  terminals={panel}
                  canOpen
                  outputs={here.filter(({ has_started }) => has_started).map((session) => ({ id: session.id, name: session.name, family: session.family, session: agents.terminal(session) }))}
                  output={here.some(({ id }) => id === output) ? output : undefined}
                  onOutput={setOutput}
                  onContext={terminalContext(place)}
                  onRaise={(tab) => update((current) => terminalToCentre(current, place, tab))}
                  focusTurn={focusTurn}
                  layout={dock}
                  onLayout={setDock}
                />
              </RenderBoundary>
            )}
          </div>
          {right.isOpen && (
            <>
              <Separator
                label={t("rightPanelWidth")}
                value={right.width}
                min={RIGHT_MIN}
                max={RIGHT_MAX}
                onDrag={(clientX) => {
                  const edge = middle.current?.querySelector(".ws-rail-right")?.getBoundingClientRect().left;
                  if (edge !== undefined) resizeRight(edge - clientX);
                }}
                onStep={(direction) => resizeRight(clamp(right.width - direction * RIGHT_STEP, RIGHT_MIN, RIGHT_MAX))}
                onReset={() => setRight({ ...right, width: START_RIGHT.width })}
              />
              <aside className="ws-right" aria-label={RIGHT_PANELS[right.panel].title}>
                {folder ? (
                  <RenderBoundary resetKey={`${right.panel}:${place}`} area={RIGHT_PANELS[right.panel].title}>
                    <ReviewView shelf={shelf} worktree={selected} branch={viewed}>
                      {right.panel === "files" && <FilesPanel worktree={place} title={branchOf(place)} goal={fileGoal} current={shown?.kind === "file" ? shown.path : undefined} onOpen={(path, isPinned) => { setFileGoal(undefined); show({ kind: "file", path, worktree: place, isPreview: !isPinned }); }} />}
                      {right.panel === "search" && <SearchPanel root={folder.path} search={search} focusTurn={searchTurn} onContext={(hit) => attach(hit.repository, nameIn(hit.repository, hit.path), hit.start_line, hit.text.split("\n"), { file: hit.path })} />}
                      {right.panel === "ask" && <AskPanel key={asking.scope} state={asking} place={branchOf(place)} focusTurn={askTurn} onOpen={(worktree, citation) => openFile(worktree, citation.path, citation.start_line, citation)} onModelSettings={onModelSettings} />}
                      {right.panel === "changes" && (diffGroup && isShown ?
                        <SessionChanges branches={agents.branches} key={groupKey} active={diffGroup.active} others={diffGroup.others} included={includedByTab[groupKey] ?? []} onGit={setGit} view={gitView}
                          onSession={(id) => { const session = sessions.find((item) => item.id === id); if (session) pickSession(session); }}
                          toggle={(id) => setIncludedByTab((all) => ({ ...all, [groupKey]: toggleSource(all[groupKey] ?? [], id) }))}>
                          {treeChanges()}
                        </SessionChanges> : treeChanges())}
                      {right.panel === "comments" && <CommentsPanel key={reviewKey(place, viewed)} progress={reviewProgress(reviews[choice?.path ?? ""], worktreeRevision(statusOf(place)))} onProgress={(progress) => choice && record(choice.path, progress)} onCompose={compose} onShow={showDiff} />}
                    </ReviewView>
                  </RenderBoundary>
                ) : (
                  <div className="fl-card" />
                )}
              </aside>
            </>
          )}
          <RightIcons shown={right.isOpen ? right.panel : undefined} comments={comments} onPick={toggleRight} lead={<InboxBell feed={inbox} trees={choices} onOpen={openInboxItem} />} />
        </div>
      </AppShell>
      {git && gitTree && <RenderBoundary key={git.worktree} area={t("dialog")} onClose={() => setGit(undefined)}><GitDialog goal={git} onGoal={setGit} path={gitTree.path} sources={gitSources} status={statusOf(git.worktree)} view={gitView} onClose={() => setGit(undefined)} /></RenderBoundary>}
      {request && request.root === root && <RenderBoundary key={root} area={t("dialog")} onClose={() => setRequest(undefined)}><AgentRequest request={request.draft} status={request.draft.handoff && statusOf(request.draft.handoff.treeId)} tree={choices.find(({ path }) => path === request.draft.worktree)} liveSessions={sessions} sessions={receivers(request.draft, sessions, agents.agents ?? [])} onSend={deliver} onClose={() => setRequest(undefined)} /></RenderBoundary>}
      <InboxToasts feed={inbox} trees={choices} onOpen={openInboxItem} host={frame.current?.closest(".fl-root")} />
      {contextMenu.menu && <ContextMenu menu={contextMenu.menu} onClose={contextMenu.close} />}
      {(contextFailure || agents.isLate) && <div className="ws-context-error" role="alert">{contextFailure ?? t("sessionsAreNotAnswering")}</div>}
      {creating && frame.current && (
        <RenderBoundary area={t("dialog")} onClose={() => setCreating(undefined)}>
          <NewAgent
            worktree={creating.worktree}
            anchor={creating.anchor}
            root={frame.current.closest<HTMLElement>(".fl-root")!}
            agents={agents}
            taken={[...choices.flatMap(({ branch, path }) => [branch ?? "", path]), ...sessions.map(({ branch }) => branch)]}
            sharing={sessions.filter((session) => session.worktree === creating.worktree.path && isActive(session)).map(({ name }) => name)}
            onSettings={() => {
              setCreating(undefined);
              onAgentSettings();
            }}
            onCreated={created}
            onClose={() => setCreating(undefined)}
          />
        </RenderBoundary>
      )}
    </div>
  );
}

function ChangesPanel({ branches, onBranch, onOpen, onGit, hasGitButton, view }: { branches: BranchGroups; onBranch: (name: string) => void; onOpen: () => void; onGit: (goal: GitGoal) => void; hasGitButton: boolean; view: ChangeView }) {
  return (
    <div className="rv-panel" onClickCapture={(event) => (event.target as Element).closest(".rv-file:not(.rv-branch, .lc-root *)") && onOpen()}>
      <ReviewFilesPanel branches={branches} onBranch={onBranch} onGit={onGit} hasGitButton={hasGitButton} view={view} />
    </div>
  );
}
