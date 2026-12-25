import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import type { CSSProperties } from "react";
import { chooseFolder, chooseWorktreeDirectory, currentFolder, listConfiguredAgents, setAgentEnabled, toFailure } from "./core";
import type { ConfiguredAgent, Failure, Meta, OpenedFolder } from "./core";
import {
  AppShell,
  AgentIcon,
  Button,
  CloseIcon,
  CodeSearchIcon,
  CommandMenu,
  DEFAULT_SHELL_LAYOUT,
  EmptyState,
  FolderIcon,
  OverviewIcon,
  PageHeader,
  PlusIcon,
  SettingsIcon,
  Sidebar,
  SidebarIcon,
  SidebarItem,
  SidebarSection,
  SplitDownIcon,
  SplitRightIcon,
  SwapIcon,
  Tag,
  TerminalIcon,
  ThemeIcon,
  TooltipLayer,
  usePersistentState,
} from "./kit";
import type { DiffMode, ShellLayout, SplitLayout } from "./kit";
import { AppStatus } from "./screens/AppStatus";
import { CodeSearch } from "./screens/CodeSearch";
import { Agents } from "./screens/Agents";
import { FailureNotice } from "./screens/FailureNotice";
import { Overview } from "./screens/Overview";
import { ReviewPage } from "./screens/ReviewPage";
import { useReviewSession } from "./screens/useReviewNotes";
import { MODULE_ICONS, SettingsPage } from "./screens/SettingsPage";
import { START_DOCK, TerminalDock, isDockLayout, unfolded } from "./screens/TerminalDock";
import { useTerminals } from "./screens/useTerminals";
import { MODULES, isOverrides, valueOf, withValue } from "./screens/settingsCatalog";
import type { ModuleId } from "./screens/settingsCatalog";

type View = "overview" | "search" | "agents" | "review" | "settings";

const TITLES: Record<View, string> = { overview: "Tổng quan", search: "Tìm mã", agents: "Agent", review: "Soát diff", settings: "Cài đặt" };
const START_SHELL: ShellLayout = { ...DEFAULT_SHELL_LAYOUT, width: 186 };
const START_RATIO = 0.32;

const darkQuery = matchMedia("(prefers-color-scheme: dark)");
const watchDark = (notify: () => void) => {
  darkQuery.addEventListener("change", notify);
  return () => darkQuery.removeEventListener("change", notify);
};

const isShellLayout = (value: unknown): value is ShellLayout => {
  const layout = value as ShellLayout | null;
  return typeof layout?.width === "number" && layout.width >= 150 && layout.width <= 300 && typeof layout.collapsed === "boolean";
};
const isRatio = (value: unknown): value is number => typeof value === "number" && value >= 0.1 && value <= 0.9;
const isDiffMode = (value: unknown): value is DiffMode => value === "inline" || value === "split";
const isBoolean = (value: unknown): value is boolean => typeof value === "boolean";

export function App() {
  const [shell, setShell] = usePersistentState("shell-layout", START_SHELL, isShellLayout);
  const [overrides, setOverrides] = usePersistentState("settings", {}, isOverrides);
  const [ratio, setRatio] = usePersistentState("search-ratio", START_RATIO, isRatio);
  const [diffMode, setDiffMode] = usePersistentState<DiffMode>("diff-mode", "inline", isDiffMode);
  const [module, setModule] = useState<ModuleId>("appearance");
  const [view, setCurrentView] = useState<View>("search");
  const [folder, setFolder] = useState<OpenedFolder | null>();
  const [failure, setFailure] = useState<Failure>();
  const [query, setQuery] = useState("");
  const [lastRead, setLastRead] = useState<Meta>();
  const [agents, setAgents] = useState<ConfiguredAgent[]>([]);
  const [agentRatio, setAgentRatio] = usePersistentState("agent-ratio", START_RATIO, isRatio);
  const [agentFlipped, setAgentFlipped] = usePersistentState("agent-flipped", false, isBoolean);
  const [dock, setDock] = usePersistentState("terminal-dock", START_DOCK, isDockLayout);
  const review = useReviewSession(folder?.path);
  const isSystemDark = useSyncExternalStore(watchDark, () => darkQuery.matches);

  const chosenTheme = valueOf(overrides, "appearance.theme");
  const theme = chosenTheme === "system" ? (isSystemDark ? "dark" : "light") : (chosenTheme as string);
  const codeSize = valueOf(overrides, "appearance.code_size") as number;
  const terminals = useTerminals(folder ?? undefined, theme, codeSize);
  const split = { ratio, flipped: valueOf(overrides, "layout.evidence_side") === "left" };

  const setSplit = (next: SplitLayout) => {
    if (next.ratio !== ratio) setRatio(next.ratio);
    if (next.flipped !== split.flipped) setOverrides(withValue(overrides, "layout.evidence_side", next.flipped ? "left" : "right"));
  };
  const setView = (next: View) => {
    setCurrentView(next);
    if (dock.view === "maximized") setDock({ ...dock, view: "open" });
  };
  const openSettings = (id: ModuleId) => {
    setModule(id);
    setView("settings");
  };
  const isDockOpen = dock.view === "open" || dock.view === "maximized";
  const showTerminal = () => {
    if (folder && terminals.tabs.tabs.length === 0) terminals.open();
    setDock(unfolded(dock));
  };
  const toggleTerminal = () => (isDockOpen ? setDock({ ...dock, view: terminals.tabs.tabs.length > 0 ? "folded" : "hidden" }) : showTerminal());
  const inTerminal = (action: () => void) => () => {
    action();
    setDock(unfolded(dock));
  };
  const resetLayout = () => {
    setDock({ ...dock, height: START_DOCK.height });
    setRatio(START_RATIO);
    setShell(START_SHELL);
  };

  const use = useCallback(async (request: () => Promise<OpenedFolder | null>, isFirst: boolean) => {
    try {
      const next = await request();
      setFailure(undefined);
      if (!next && !isFirst) return;
      setFolder(next);
      setQuery("");
      setLastRead(undefined);
    } catch (reason) {
      setFailure(toFailure(reason));
    }
  }, []);
  const openFolder = () => void use(chooseFolder, false);

  useEffect(() => void use(currentFolder, true), [use]);
  useEffect(() => { void listConfiguredAgents().then(setAgents).catch((reason) => setFailure(toFailure(reason))); }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "," || !(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey) return;
      event.preventDefault();
      setView("settings");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.code !== "Backquote" || !event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
      event.preventDefault();
      toggleTerminal();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const toggleSidebar = () => setShell({ ...shell, collapsed: !shell.collapsed });
  const actions: Record<string, () => void> = {
    overview: () => setView("overview"),
    search: () => setView("search"),
    agents: () => setView("agents"),
    review: () => setView("review"),
    settings: () => setView("settings"),
    open: openFolder,
    terminal: showTerminal,
    "terminal:new": inTerminal(() => terminals.open()),
    "terminal:row": inTerminal(() => terminals.split("row")),
    "terminal:column": inTerminal(() => terminals.split("column")),
    "terminal:close": () => terminals.active !== undefined && terminals.close(terminals.active),
    sidebar: toggleSidebar,
    swap: () => {
      setView("search");
      setSplit({ ...split, flipped: !split.flipped });
    },
    theme: () => setOverrides(withValue(overrides, "appearance.theme", theme === "dark" ? "light" : "dark")),
    ...Object.fromEntries(MODULES.map((item) => [`settings:${item.id}`, () => openSettings(item.id)])),
  };
  const commands = [
    { id: "overview", label: "Tổng quan", group: "Đi tới màn", icon: <OverviewIcon /> },
    { id: "search", label: "Tìm mã", group: "Đi tới màn", icon: <CodeSearchIcon /> },
    { id: "agents", label: "Agent", group: "Đi tới màn", icon: <AgentIcon /> },
    { id: "review", label: "Soát diff", group: "Đi tới màn", icon: <CodeSearchIcon /> },
    { id: "settings", label: "Mở Cài đặt", group: "Đi tới màn", icon: <SettingsIcon />, shortcut: "⌘," },
    { id: "open", label: "Mở thư mục khác", group: "Không gian làm việc", icon: <FolderIcon /> },
    { id: "terminal", label: "Terminal", group: "Đi tới màn", icon: <TerminalIcon />, shortcut: "⌃`" },
    ...(folder
      ? [
          { id: "terminal:new", label: "Terminal mới", group: "Terminal", icon: <PlusIcon />, shortcut: "⌘T" },
          { id: "terminal:row", label: "Chia ngang", group: "Terminal", icon: <SplitRightIcon />, shortcut: "⌘D" },
          { id: "terminal:column", label: "Chia dọc", group: "Terminal", icon: <SplitDownIcon />, shortcut: "⇧⌘D" },
        ]
      : []),
    ...(terminals.active === undefined ? [] : [{ id: "terminal:close", label: "Đóng ô", group: "Terminal", icon: <CloseIcon />, shortcut: "⌘W" }]),
    { id: "sidebar", label: shell.collapsed ? "Mở thanh bên" : "Gập thanh bên", group: "Bố cục", icon: <SidebarIcon />, shortcut: "⌘B" },
    { id: "swap", label: "Đảo hai cột", group: "Bố cục", icon: <SwapIcon /> },
    { id: "theme", label: theme === "dark" ? "Chuyển sang nền sáng" : "Chuyển sang nền tối", group: "Giao diện", icon: <ThemeIcon /> },
    ...MODULES.map((item) => ({ id: `settings:${item.id}`, label: item.title === "Tìm mã" ? "Cài đặt tìm mã" : item.title, group: "Cài đặt", icon: MODULE_ICONS[item.id] })),
  ];

  const path =
    view === "settings" ? [] : [{ label: "Workspace" }, ...(folder ? [{ label: folder.name, onSelect: view === "overview" ? undefined : () => setView("overview") }] : [])];

  return (
    <main
      className="fl-root app"
      data-theme={theme}
      data-motion={valueOf(overrides, "appearance.motion") === "reduce" ? "reduce" : undefined}
      data-wrap={valueOf(overrides, "appearance.code_wrap") || undefined}
      style={{ "--app-code-size": `${codeSize}px` } as CSSProperties}
    >
      <div className="workspace">
        <AppShell
          layout={shell}
          onLayoutChange={setShell}
          separatorLabel="Độ rộng thanh điều hướng"
          sidebar={
            <Sidebar label="Điều hướng FLOW" toggleShortcut="⌘B" collapsed={shell.collapsed} toggleLabel="Gập hoặc mở điều hướng" onToggle={toggleSidebar}>
              <CommandMenu
                label="Tìm chức năng"
                placeholder="Tìm chức năng"
                shortcutLabel="⌘K"
                closeLabel="Esc"
                commands={commands}
                emptyLabel={(text) => `Không có chức năng khớp “${text}”`}
                onRun={(id) => actions[id]?.()}
              />
              <SidebarSection title="Không gian làm việc">
                <SidebarItem icon={<OverviewIcon />} label={TITLES.overview} current={view === "overview"} onClick={() => setView("overview")} />
                <SidebarItem icon={<CodeSearchIcon />} label={TITLES.search} current={view === "search"} onClick={() => setView("search")} />
                <SidebarItem icon={<AgentIcon />} label={TITLES.agents} current={view === "agents"} onClick={() => setView("agents")} />
                <SidebarItem icon={<CodeSearchIcon />} label={TITLES.review} current={view === "review"} onClick={() => setView("review")} />
                <SidebarItem icon={<TerminalIcon />} label="Terminal" expanded={isDockOpen} onClick={toggleTerminal} />
              </SidebarSection>
              <SidebarSection>
                <SidebarItem icon={<SettingsIcon />} label={TITLES.settings} current={view === "settings"} onClick={() => setView("settings")} />
              </SidebarSection>
            </Sidebar>
          }
        >
          <PageHeader
            pathLabel="Đường dẫn"
            path={path}
            title={TITLES[view]}
            actions={
              view === "settings" ? (
                <Tag tone="idle">Dữ liệu mẫu</Tag>
              ) : (
                folder && (
                  <Button icon={<FolderIcon />} onClick={openFolder}>
                    Mở thư mục khác
                  </Button>
                )
              )
            }
          />
          {view === "settings" ? (
            <SettingsPage module={module} onModule={setModule} overrides={overrides} onOverrides={setOverrides} repos={folder ? [folder.path] : []} onResetLayout={resetLayout} agents={agents} onToggleAgent={(name, enabled) => void setAgentEnabled(name, enabled).then(setAgents).catch((reason) => setFailure(toFailure(reason)))} onChooseWorktreeDirectory={() => void chooseWorktreeDirectory().catch((reason) => setFailure(toFailure(reason)))} />
          ) : view === "agents" ? (
            <Agents folder={folder ?? null} agents={agents} split={{ ratio: agentRatio, flipped: agentFlipped }} onSplit={(layout) => { setAgentRatio(layout.ratio); setAgentFlipped(layout.flipped); }} onOpenSettings={() => openSettings("data")} />
          ) : folder && !failure ? (
            view === "overview" ? (
              <Overview lastRead={lastRead} onSearch={() => setView("search")} />
            ) : view === "review" ? (
              <ReviewPage key={folder.path} session={review} mode={diffMode} onMode={setDiffMode} split={split} onSplit={setSplit} />
            ) : (
              <CodeSearch key={folder.path} folder={folder} query={query} onQuery={setQuery} split={split} onSplit={setSplit} onRead={setLastRead} />
            )
          ) : (
            <section className="overview app-start">
              {failure ? (
                <FailureNotice title="Chưa mở được thư mục" failure={failure} />
              ) : (
                folder === null && <EmptyState title="Chưa mở thư mục nào" />
              )}
              {(failure || folder === null) && (
                <Button icon={<FolderIcon />} variant="primary" onClick={openFolder}>
                  Mở thư mục
                </Button>
              )}
            </section>
          )}
          {dock.view !== "hidden" && <TerminalDock terminals={terminals} folder={folder ?? undefined} layout={dock} onLayout={setDock} onOpenFolder={openFolder} />}
        </AppShell>
        <AppStatus folder={folder ?? undefined} lastRead={lastRead} overrides={overrides} onSettings={openSettings} />
      </div>
      <TooltipLayer />
    </main>
  );
}
