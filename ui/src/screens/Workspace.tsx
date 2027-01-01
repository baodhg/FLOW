import type { AskCitation } from "../ask";
import { diffSources, toggleSource } from "../sessionDiff";
import { SessionChanges } from "./SessionChanges";
import { receivers, supportsHandoff } from "../handoff";
import { useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { copyText } from "../clipboard";
import { recordReview, reviewItems, reviewProgress, worktreeRevision } from "../agentWorkflow";
import type { AgentRequest as Request, ContextAttachment, ReviewProgress } from "../agentWorkflow";
import { listedBranches, versionOf } from "../branchTrail";
import type { BranchGroups } from "../branchTrail";
import { failureReason, openRelease } from "../core";
import type { AgentSession, CompareMode, Failure, InboxItem, Meta, OpenedFolder, PastSession, WorktreeChoice } from "../core";
import type { InterfaceStore } from "../interfaceStore";
import { AgentIcon, AppShell, Button, CodeSearchIcon, DEFAULT_SHELL_LAYOUT, FlowMark, FolderIcon, SearchIcon, Sidebar, TerminalIcon } from "../kit";
import type { Command, DiffMode, ShellLayout } from "../kit";
import { fileSourceKey, nameIn, pathIn } from "../searchHits";
import type { SplitDirection } from "../terminalLayout";
import { activeTab, closeGroup, closeTab, isPassing, moveTab, moveToSide, openTab, resizeGroups, selectGroup, splitGroup, tabKey, tabsOf } from "../workspaceLayout";
import type { Centre, WorkTab } from "../workspaceLayout";
import { EMPTY_WORKSPACE, centreSet, isWorkspaceState, panelSet, withoutWorktree } from "../workspaceState";
import type { WorkspaceState } from "../workspaceState";
import { SidebarLists } from "./ActivityList";
import { AgentTab } from "./AgentTab";
import { AgentRequest } from "./AgentRequest";
import { CentreTerminal } from "./CentreTerminal";
import { CommandTab } from "./CommandTab";
import { CommentsPanel } from "./CommentsPanel";
import { DiffTab } from "./DiffTab";
import { FailureNotice } from "./FailureNotice";
import { FolderChanges } from "./FolderChanges";
import type { LineGoal } from "./FileTab";
import { FilesPanel } from "./FilesPanel";
import type { TreeGoal } from "./FilesPanel";
import { InboxBell, InboxToasts } from "./Inbox";
import { HistoryTab } from "./HistoryTab";
import { NewAgent } from "./NewAgent";
import { QuickOpen } from "./QuickOpen";
import { ReviewKeeper, ReviewShelf, ReviewView, firstChoice, notesKey, reviewKey, usableMode } from "./ReviewContext";
import type { FileGoal } from "./ReviewContext";
import { GitDialog } from "./GitDialog";
import type { ChangeView, GitGoal } from "./GitDialog";
import { ReviewFilesPanel } from "./ReviewFilesPanel";
import { RenderBoundary } from "./RenderBoundary";
import type { AskLimits } from "./settingsCatalog";
import type { RightPanel as Panel } from "./SideBars";
import { TabGroups } from "./TabGroups";
import { TerminalDock } from "./TerminalDock";
import { isActive } from "./useAgents";
import type { Agents, ShownAgent } from "./useAgents";
import type { SearchToggle } from "./useCodeSearch";
import { useInbox } from "./useInbox";
import { WorkspaceAsk, WorkspaceAskPanel } from "./WorkspaceAsk";
import { SearchedFileTab, WorkspaceSearch, WorkspaceSearchPanel } from "./WorkspaceSearch";
import { useInterface } from "./useInterface";
import { useNarrow } from "./useNarrow";
import { useWorktrees } from "./useReview";
import { useReviewSession } from "./useReviewNotes";
import { useStable } from "./useStable";
import { useTerminals } from "./useTerminals";
import { ownTrail } from "./worktrees";
import { t } from "../language";
import { RightPanel, START_RIGHT, isRightLayout } from "./RightPanel";
import { useAgentRequest } from "./useAgentRequest";
import { useBottomDock } from "./useBottomDock";
import { useWorkspaceCommands } from "./useWorkspaceCommands";
import { useWorkspaceMenus } from "./useWorkspaceMenus";
import { useWorkspaceSync } from "./useWorkspaceSync";
import { commandAt, tabFaces } from "./workspaceTabs";
import { ROOT, worktreeLookup } from "./worktreeLookup";

export const START_SHELL: ShellLayout = { ...DEFAULT_SHELL_LAYOUT, width: 248 };
const KEPT_FOLDERS = 20;

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null && !Array.isArray(value);
const isDiffMode = (value: unknown): value is DiffMode => value === "inline" || value === "split";
export const isShellLayout = (value: unknown): value is ShellLayout => {
  const layout = value as ShellLayout | null;
  return typeof layout?.width === "number" && layout.width >= 150 && layout.width <= 300 && typeof layout.collapsed === "boolean";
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
  const trees = worktreeLookup({ root, name: folder?.name, choices, branches: agents.branches });
  const { find, idAt, idOf, isFolder, statusOf, branchOf } = trees;
  const choice = find(selected);
  const sessions = agents.sessions ?? [];
  const here = choice ? sessions.filter((session) => session.worktree === choice.path) : [];

  const review = useReviewSession(root);
  const [seen, setSeen] = useState<Record<string, string | undefined>>({});
  const [shelf] = useState(() => new ReviewShelf());
  const terminals = useTerminals({ root, state, update, theme, fontSize: codeSize });
  const panel = terminals.at(panelSet(place), place);
  const dock = useBottomDock({ store, panel, place, agents: here.length, canOpen: root !== undefined, isShown, update, onShow });
  const [searchTurn, setSearchTurn] = useState(0);
  const [lines, setLines] = useState<Record<string, LineGoal>>({});
  const [goals, setGoals] = useState<Record<string, FileGoal>>({});
  const [pastTitles, setPastTitles] = useState<ReadonlyMap<string, string>>(new Map());
  const [creating, setCreating] = useState<{ worktree: WorktreeChoice & { id: string }; anchor?: DOMRect }>();
  const request = useAgentRequest(root, (session) => pickSession(session));
  const [records, setRecords] = useState<Record<string, Record<string, ReviewProgress>>>({});
  const reviews = records[root ?? ""] ?? {};
  const record = (path: string, progress: ReviewProgress) => {
    if (root === undefined) return;
    setRecords((all) => ({ ...all, [root]: { ...all[root], [path]: recordReview(all[root]?.[path], progress) } }));
  };
  const compose = (draft: Request) => {
    onShow();
    setContextFailure(undefined);
    request.compose(draft);
  };
  const [contextFailure, setContextFailure] = useState<string>();
  const frame = useRef<HTMLDivElement>(null);
  const shown = activeTab(centre);
  const [includedByTab, setIncludedByTab] = useState<Record<string, number[]>>({});
  const diffGroup = shown?.kind === "agent" && shown.worktree === place ? diffSources(shown.session, place, sessions, choices) : undefined;
  const groupKey = JSON.stringify([root, diffGroup?.active.id, place]);
  const [git, setGit] = useState<GitGoal>();
  const gitTree = git && (isFolder(git.worktree) ? undefined : find(git.worktree));
  const gitSources = git && gitTree ? sessions.filter(({ worktree }) => worktree === gitTree.path).flatMap(({ id }) => diffSources(id, git.worktree, sessions, choices)?.active ?? []) : [];
  const toggleGit = () => setGit(git ? undefined : { worktree: place, scope: diffGroup?.active.id });
  const tabs = useMemo(() => tabsOf(centre), [centre]);

  const show = useStable((tab: WorkTab) => {
    onShow();
    update((current) => ({ ...current, worktree: tab.kind === "history" && !choices.some(({ id }) => id === tab.worktree) ? current.worktree : tab.worktree, centre: openTab(current.centre, tab) }));
  });
  const pickWorktree = useStable((id: string) => show({ kind: "diff", worktree: id }));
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
  const showRight = useStable((id: Panel) => {
    onShow();
    setRight((layout) => ({ ...layout, panel: id, isOpen: true }));
    if (id === "search") setSearchTurn((turn) => turn + 1);
    if (id === "ask") setAskTurn((turn) => turn + 1);
  });
  const toggleRight = (id: Panel) => (right.isOpen && right.panel === id && isShown ? setRight({ ...right, isOpen: false }) : showRight(id));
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
    void copyText(isRelative ? path : `${find(worktree)?.path ?? root ?? ""}/${path}`).catch((reason: unknown) => setContextFailure(failureReason(reason)));
  });
  const places = { onOpenFile: openFile, onOpenHead: openHead, onShowInFiles: showInFiles, onCopyPath: copyPath };
  const openHit = useStable((path: string, owner: string) => {
    setLines(({ [fileSourceKey(root, owner, path)]: _, ...all }) => all);
    show({ kind: "file", path, worktree: owner, isPreview: true });
  });
  const showComments = useStable(() => showRight("comments"));
  const [askTurn, setAskTurn] = useState(0);
  const attach = (worktree: string, label: string, first: number, lines: string[], from?: Partial<Pick<ContextAttachment, "file" | "isWhole">>) => {
    const source = find(worktree)?.path ?? (worktree === ROOT ? root : undefined);
    if (source === undefined) return setContextFailure(t("worktreeWorktreeNoLongerExists", { worktree }));
    compose({ worktree: source, instruction: "", attachments: [{ worktree: source, label, first, lines, ...from }] });
  };
  const terminalContext = (worktree: string) => (text: string) => attach(worktree, "Terminal selection", 1, text.split("\n"));

  const folderChanges = (worktree: string) => {
    const item = find(worktree);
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

  const { fileTurn, refresh } = useWorkspaceSync({ root, agents, list, trees, past: pastTitles, update, onFailure: setContextFailure });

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

  const split = (group: string, direction: SplitDirection) => arrange((current) => splitGroup(selectGroup(current, group), direction, crypto.randomUUID()));
  const close = (tab: WorkTab) => arrange((current) => closeTab(current, tabKey(tab)));
  const closeCurrent = () => arrange((current) => (shown ? closeTab(current, tabKey(shown)) : closeGroup(current, current.active)));
  const closeTerminal = (tab: WorkTab) => (tab.kind === "terminal" ? terminals.at(centreSet(tab.id), tab.worktree).closeTab(tab.id) : close(tab));

  const { commands: allCommands, run } = useWorkspaceCommands({
    actions: {
      review: awaitingReview[0] && (() => openReview(awaitingReview[0]!.session.worktree)),
      request: choice && (() => compose({ worktree: choice.path, instruction: "", attachments: [] })),
      agent: choice && (() => askAgent()),
      terminal: folder && dock.open,
      git: choice && choice.kind !== "folder" ? toggleGit : undefined,
      diff: choice && (() => pickWorktree(place)),
      reload: folder && refresh,
      raise: dock.hasTerminal ? () => dock.raise() : undefined,
      lower: shown?.kind === "terminal" ? () => dock.lower(shown.id) : undefined,
      "split-row": folder && (() => split(centre.active, "row")),
      "split-column": folder && (() => split(centre.active, "column")),
      left: () => setShell({ ...shell, collapsed: !shell.collapsed }),
      dock: folder && dock.toggle,
      right: () => setRight({ ...right, isOpen: !right.isOpen }),
    },
    isLeftShown: !shell.collapsed,
    isRightShown: right.isOpen,
    others: commands,
    onOther: onCommand,
    onShow,
    onPanel: showRight,
    onTogglePanel: toggleRight,
    onCloseTab: isShown ? closeCurrent : undefined,
  });

  const face = tabFaces({ trees, sessions, branches: agents.branches, pastTitles, terminals });
  const body = (tab: WorkTab, isCurrent: boolean): ReactNode => {
    if (tab.kind === "diff" && isFolder(tab.worktree)) return folderChanges(tab.worktree);
    if (tab.kind === "diff") return <DiffTab key={tabKey(tab)} shelf={shelf} worktree={tab.worktree} branch={tab.branch} mode={diffMode} onMode={setDiffMode} onComments={showComments} onOpenFile={openFile} />;
    if (tab.kind === "file") {
      const source = fileSourceKey(root, tab.worktree, tab.revision ? `${tab.revision}:${tab.path}` : tab.path);
      return <SearchedFileTab key={source} revision={tab.revision} path={tab.path} worktree={tab.worktree} goal={lines[source]} version={fileTurn} mode={diffMode} onMode={setDiffMode} onContext={(first, lines, isWhole) => attach(tab.worktree, nameIn(tab.worktree, tab.path), first, lines, tab.revision ? undefined : { file: tab.path, ...(isWhole && { isWhole }) })} />;
    }
    if (tab.kind === "terminal") return <CentreTerminal key={tab.id} terminals={terminals.at(centreSet(tab.id), tab.worktree)} isCurrent={isCurrent && isShown} onLower={() => dock.lower(tab.id)} onContext={terminalContext(tab.worktree)} />;
    if (tab.kind === "history") return pastTitles.has(tab.session) ? <HistoryTab key={tab.session} id={tab.session} agents={agents} onResumed={created} onOpen={pickSession} onSettings={onAgentSettings} /> : null;
    if (tab.kind === "command") {
      const found = commandAt(sessions, tab.terminal);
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
    return <AgentTab handoff={handoff} key={session.id} session={session} trail={ownTrail(session, sessions, agents.branches)} branch={trees.branchHere(session)} terminal={session.has_started ? agents.terminal(session) : undefined} setup={!session.has_started && session.setup ? agents.commandTerminal(session.setup.terminal, session.worktree) : undefined} isCurrent={isCurrent && isShown} onCommand={(terminal) => show({ kind: "command", terminal, worktree: tab.worktree })} onChanged={agents.refresh} onRemoved={removed} onRequest={(text) => compose({ worktree: session.worktree, instruction: "", attachments: text ? [{ worktree: session.worktree, label: `Terminal ${session.name}`, first: 1, lines: text.split("\n") }] : [] })} onReview={() => openReview(session.worktree)} />;
  };

  const menus = useWorkspaceMenus({ root, centre, trees, agents, sessions, nameOf: (tab) => face(tab).name, onArrange: arrange, onClose: closeTerminal, onShow: show, onLower: dock.lower, onNewAgent: askAgent, onSession: pickSession, onWorktree: pickWorktree, onFailure: setContextFailure });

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
          <Button icon={<TerminalIcon />} shortcutLabel="⌃⇧`" onClick={dock.open}>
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
  const comments = review.notesOf(notesKey(reviewKey(selected ?? "", viewed), modeOf(selected, viewed))).comments.length;

  const gitView = { modelServer, mode: diffMode, onMode: setDiffMode, ...places, notes: review, agents: sessions, onCompose: (request: Request) => { setGit(undefined); compose(request); }, onNewAgent: (worktree: string) => { const tree = find(worktree); if (tree) askAgent(tree); }, seen, onSeen: (key: string, mark: string | undefined) => setSeen((all) => ({ ...all, [key]: mark })) };
  const treeChanges = () => isFolder(selected) ? folderChanges(selected!) : <ChangesPanel branches={listed} onBranch={pickBranch} onOpen={showDiff} onGit={setGit} hasGitButton={!diffGroup} view={gitView} />;
  const rightPanel = folder && (
    <ReviewView shelf={shelf} worktree={selected} branch={viewed}>
      {right.panel === "files" && <FilesPanel worktree={place} title={branchOf(place)} goal={fileGoal} current={shown?.kind === "file" ? shown.path : undefined} onOpen={(path, isPinned) => { setFileGoal(undefined); show({ kind: "file", path, worktree: place, isPreview: !isPinned }); }} />}
      {right.panel === "search" && <WorkspaceSearchPanel root={folder.path} focusTurn={searchTurn} onContext={(hit) => attach(hit.repository, nameIn(hit.repository, hit.path), hit.start_line, hit.text.split("\n"), { file: hit.path })} />}
      {right.panel === "ask" && <WorkspaceAskPanel place={branchOf(place)} focusTurn={askTurn} onOpen={(worktree, citation) => openFile(worktree, citation.path, citation.start_line, citation)} onModelSettings={onModelSettings} />}
      {right.panel === "changes" && (diffGroup && isShown ?
        <SessionChanges branches={agents.branches} key={groupKey} active={diffGroup.active} others={diffGroup.others} included={includedByTab[groupKey] ?? []} onGit={setGit} view={gitView}
          onSession={(id) => { const session = sessions.find((item) => item.id === id); if (session) pickSession(session); }}
          toggle={(id) => setIncludedByTab((all) => ({ ...all, [groupKey]: toggleSource(all[groupKey] ?? [], id) }))}>
          {treeChanges()}
        </SessionChanges> : treeChanges())}
      {right.panel === "comments" && <CommentsPanel key={reviewKey(place, viewed)} progress={reviewProgress(reviews[choice?.path ?? ""], worktreeRevision(statusOf(place)))} onProgress={(progress) => choice && record(choice.path, progress)} onCompose={compose} onShow={showDiff} />}
    </ReviewView>
  );
  return (
    <WorkspaceSearch input={[root, list, searchToggles, onRead, openHit]}>
      <WorkspaceAsk input={[root, place, modelServer, usesHarness, askLimits]}>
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
                  commands={allCommands}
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
                {folder && <RenderBoundary area={t("worktreesAndAgents")}><SidebarLists reviews={awaitingReview} root={root} shownPast={shown?.kind === "history" ? shown.session : undefined} onPast={openPast} onChange={openChange} list={list} failure={agents.failure} sessions={sessions} branches={agents.branches} selected={selected} shownSession={shown?.kind === "agent" ? shown.session : undefined} onWorktree={pickWorktree} onReview={openReview} onSession={(session: ShownAgent) => pickSession(session)} onNewAgent={askAgent} onTreeMenu={menus.openTreeMenu} onSessionMenu={menus.openSessionMenu} /></RenderBoundary>}
              </Sidebar>
            }
          >
            <RightPanel layout={right} onLayout={setRight} place={place} comments={comments} onPick={toggleRight} lead={<InboxBell feed={inbox} trees={choices} onOpen={openInboxItem} />} panel={rightPanel}>
              <div className="ws-centre" data-dock={dock.layout.view}>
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
                  onTabMenu={menus.openTabMenu}
                  onRunMenu={menus.openRunMenu}
                />
                {folder && dock.layout.view !== "hidden" && (
                  <RenderBoundary key={place} area="Terminal">
                    <TerminalDock
                      terminals={panel}
                      canOpen
                      outputs={here.filter(({ has_started }) => has_started).map((session) => ({ id: session.id, name: session.name, family: session.family, session: agents.terminal(session) }))}
                      output={here.some(({ id }) => id === dock.output) ? dock.output : undefined}
                      onOutput={dock.setOutput}
                      onContext={terminalContext(place)}
                      onRaise={dock.raise}
                      focusTurn={dock.focusTurn}
                      layout={dock.layout}
                      onLayout={dock.setLayout}
                    />
                  </RenderBoundary>
                )}
              </div>
            </RightPanel>
          </AppShell>
          {git && gitTree && <RenderBoundary key={git.worktree} area={t("dialog")} onClose={() => setGit(undefined)}><GitDialog goal={git} onGoal={setGit} path={gitTree.path} sources={gitSources} status={statusOf(git.worktree)} view={gitView} onClose={() => setGit(undefined)} /></RenderBoundary>}
          {request.draft && <RenderBoundary key={root} area={t("dialog")} onClose={request.close}><AgentRequest request={request.draft} status={request.draft.handoff && statusOf(request.draft.handoff.treeId)} tree={choices.find(({ path }) => path === request.draft?.worktree)} liveSessions={sessions} sessions={receivers(request.draft, sessions, agents.agents ?? [])} onSend={request.deliver} onClose={request.close} /></RenderBoundary>}
          <InboxToasts feed={inbox} trees={choices} onOpen={openInboxItem} host={frame.current?.closest(".fl-root")} />
          {menus.menu}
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
      </WorkspaceAsk>
    </WorkspaceSearch>
  );
}

function ChangesPanel({ branches, onBranch, onOpen, onGit, hasGitButton, view }: { branches: BranchGroups; onBranch: (name: string) => void; onOpen: () => void; onGit: (goal: GitGoal) => void; hasGitButton: boolean; view: ChangeView }) {
  return (
    <div className="rv-panel" onClickCapture={(event) => (event.target as Element).closest(".rv-file:not(.rv-branch, .lc-root *)") && onOpen()}>
      <ReviewFilesPanel branches={branches} onBranch={onBranch} onGit={onGit} hasGitButton={hasGitButton} view={view} />
    </div>
  );
}
