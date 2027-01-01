import { useCallback, useEffect, useState } from "react";
import type { CSSProperties } from "react";
import { chooseFolder, currentFolder, readInterface, saveInterface, toFailure } from "./core";
import type { Failure, Meta, OpenedFolder } from "./core";
import { InterfaceStore } from "./interfaceStore";
import { Button, CodeSearchIcon, FolderIcon, PageHeader, RefreshIcon, StatusIcon, Tag, ThemeIcon, TooltipLayer } from "./kit";
import type { Command } from "./kit";
import { AgentUsage } from "./screens/AgentUsage";
import { AppStatus } from "./screens/AppStatus";
import { RenderBoundary } from "./screens/RenderBoundary";
import { Overview } from "./screens/Overview";
import { MODULE_ICONS, SettingsPage } from "./screens/SettingsPage";
import { ActivityRail, VIEWS } from "./screens/SideBars";
import type { View } from "./screens/SideBars";
import { START_DOCK, isDockLayout } from "./screens/TerminalDock";
import { START_RIGHT, START_SHELL, Workspace, isRightLayout, isShellLayout } from "./screens/Workspace";
import { MODULES, isOverrides, valueOf, withValue } from "./screens/settingsCatalog";
import type { ModuleId } from "./screens/settingsCatalog";
import { useUpdates } from "./screens/UpdateSettings";
import { useAgents } from "./screens/useAgents";
import { useInterface } from "./screens/useInterface";
import { useStable } from "./screens/useStable";
import { useTheme } from "./theme";
import { showLanguage, t } from "./language";

const store = new InterfaceStore({ read: readInterface, save: saveInterface });
store.watch(() => showLanguage(valueOf(store.value("settings", {}, isOverrides), "appearance.language")));

export function App() {
  const [isReady, setReady] = useState(false);
  useEffect(() => {
    void store.load().then(() => setReady(true));
    const flush = () => void store.flush();
    window.addEventListener("pagehide", flush);
    return () => window.removeEventListener("pagehide", flush);
  }, []);
  return isReady ? <Desk /> : null;
}

function Desk() {
  const [overrides, setOverrides] = useInterface(store, "settings", {}, isOverrides);
  const [, setShell] = useInterface(store, "shell-layout", START_SHELL, isShellLayout);
  const [, setDock] = useInterface(store, "terminal-dock", START_DOCK, isDockLayout);
  const [, setRight] = useInterface(store, "right-bar", START_RIGHT, isRightLayout);
  const [module, setModule] = useState<ModuleId>("appearance");
  const [view, setView] = useState<View>("workspace");
  const [folder, setFolder] = useState<OpenedFolder | null>();
  const [failure, setFailure] = useState<Failure>();
  const [lastRead, setLastRead] = useState<Meta>();

  const theme = useTheme(valueOf(overrides, "appearance.theme"));
  const codeSize = valueOf(overrides, "appearance.code_size") as number;
  const updates = useUpdates();
  const agents = useAgents(theme, codeSize);

  const openSettings = (id: ModuleId) => {
    setModule(id);
    setView("settings");
  };
  const resetLayout = () => {
    setShell(START_SHELL);
    setRight((layout) => ({ ...layout, width: START_RIGHT.width }));
    setDock((layout) => ({ ...layout, height: START_DOCK.height }));
  };

  const use = useCallback(async (request: () => Promise<OpenedFolder | null>, isFirst: boolean) => {
    try {
      const next = await request();
      setFailure(undefined);
      if (!next && !isFirst) return;
      setFolder(next);
      setLastRead(undefined);
      if (!isFirst) setView("workspace");
    } catch (reason) {
      setFailure(toFailure(reason));
    }
  }, []);
  const openFolder = () => void use(chooseFolder, false);
  useEffect(() => void use(currentFolder, true), [use]);

  const onKey = useStable((event: KeyboardEvent) => {
    if (!event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const next = ({ "1": "workspace", "2": "overview", ",": "settings" } as Record<string, View>)[event.key];
    if (next) setView(next);
    else if (event.key === "o") openFolder();
    else return;
    event.preventDefault();
  });
  useEffect(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const actions: Record<string, () => void> = {
    ...Object.fromEntries((Object.keys(VIEWS) as View[]).map((id) => [id, () => setView(id)])),
    open: openFolder,
    theme: () => setOverrides(withValue(overrides, "appearance.theme", theme === "dark" ? "light" : "dark")),
    ...Object.fromEntries(MODULES.map((item) => [`settings:${item.id}`, () => openSettings(item.id)])),
  };
  const commands: Command[] = [
    { id: "open", label: t("openFolder"), group: "Workspace", icon: <FolderIcon />, shortcut: "⌘O" },
    ...(Object.keys(VIEWS) as View[]).map((id) => ({ id, label: VIEWS[id].title, group: t("goToView"), icon: VIEWS[id].icon, shortcut: VIEWS[id].shortcut })),
    { id: "theme", label: theme === "dark" ? t("switchToLightTheme") : t("switchToDarkTheme"), group: t("appearance"), icon: <ThemeIcon /> },
    ...MODULES.map((item) => ({ id: `settings:${item.id}`, label: item.id === "search" ? t("codeSearchSettings") : item.title, group: t("settings"), icon: MODULE_ICONS[item.id] })),
  ];
  const problem = store.failure === undefined ? undefined : toFailure(store.failure).error;

  return (
    <main
      className="fl-root app"
      data-theme={theme}
      data-motion={valueOf(overrides, "appearance.motion") === "reduce" ? "reduce" : undefined}
      data-wrap={valueOf(overrides, "appearance.code_wrap") || undefined}
      style={{ "--app-code-size": `${codeSize}px` } as CSSProperties}
    >
      <div className="workspace">
        {problem && (
          <div className="ws-unsaved" role="alert">
            <StatusIcon state="failed" />
            <b>{t("settingsNotSaved")}</b>
            <code data-tip-overflow="">{[problem.message, ...problem.causes].join(": ")}</code>
            <Button icon={<RefreshIcon />} onClick={() => void store.load()}>
              {t("reload")}
            </Button>
          </div>
        )}
        <div className="ws-app">
          <ActivityRail view={view} onView={setView} />
          <div className="ws-screen" hidden={view !== "workspace"}>
            <Workspace
              store={store}
              folder={folder ?? undefined}
              failure={failure}
              agents={agents}
              theme={theme}
              codeSize={codeSize}
              searchToggles={{ case: valueOf(overrides, "search.match_case") as boolean, word: valueOf(overrides, "search.whole_word") as boolean, regex: valueOf(overrides, "search.regex") as boolean }}
              isShown={view === "workspace"}
              commands={commands}
              onCommand={(id) => actions[id]?.()}
              onShow={() => setView("workspace")}
              onOpenFolder={openFolder}
              onAgentSettings={() => openSettings("agent")} onModelSettings={() => openSettings("model")} modelServer={valueOf(overrides, "model.endpoint") as string} usesHarness={valueOf(overrides, "harness.enabled") as boolean}
              onRead={setLastRead}
            />
          </div>
          {view !== "workspace" && (
            <div className="ws-page">
              <PageHeader
                pathLabel={t("path")}
                path={view === "settings" ? [] : [{ label: "Workspace", onSelect: () => setView("workspace") }, ...(folder ? [{ label: folder.name }] : [])]}
                title={VIEWS[view].title}
                actions={
                  view === "settings" ? (
                    <Tag tone="idle">{t("sampleData")}</Tag>
                  ) : (
                    <Button icon={<FolderIcon />} onClick={openFolder}>
                      {t("openFolder")}
                    </Button>
                  )
                }
              />
              <RenderBoundary resetKey={view} area={VIEWS[view].title}>
                {view === "settings" ? (
                  <SettingsPage
                    updates={updates}
                    module={module}
                    onModule={setModule}
                    overrides={overrides}
                    onOverrides={setOverrides}
                    repos={folder ? [folder.path] : []}
                    onResetLayout={resetLayout}
                    agents={agents}
                  />
                ) : (
                  <div className="au-page">
                    <AgentUsage>
                      <Button
                        icon={<CodeSearchIcon />}
                        onClick={() => {
                          setRight((layout) => ({ ...layout, panel: "search", isOpen: true }));
                          setView("workspace");
                        }}
                      >
                        {t("codeSearch")}
                      </Button>
                    </AgentUsage>
                    <Overview lastRead={lastRead} />
                  </div>
                )}
              </RenderBoundary>
            </div>
          )}
        </div>
        <RenderBoundary area={t("statusBar")}>
          <AppStatus folder={folder ?? undefined} lastRead={lastRead} overrides={overrides} onSettings={openSettings} />
        </RenderBoundary>
      </div>
      <TooltipLayer />
    </main>
  );
}
