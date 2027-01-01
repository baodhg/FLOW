import { useEffect, useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import {
  Button,
  AgentIcon,
  CheckIcon,
  ChevronDownIcon,
  CopyIcon,
  EyeOffIcon,
  FileIcon,
  FileLockIcon,
  FolderIcon,
  GaugeIcon,
  Kbd,
  KeyboardIcon,
  LanguageIcon,
  LayersIcon,
  LayoutIcon,
  LetterCaseIcon,
  ListIcon,
  LockIcon,
  MachineIcon,
  MonitorIcon,
  MoonIcon,
  MotionIcon,
  RefreshIcon,
  RegexIcon,
  RulesIcon,
  SearchIcon,
  CodeSearchIcon,
  SegmentedControl,
  ServerIcon,
  SettingRow,
  SettingsIcon,
  ShareIcon,
  SidebarIcon,
  Stepper,
  StillIcon,
  SunIcon,
  Switch,
  TerminalIcon,
  TextSetting,
  TextSizeIcon,
  ThemeIcon,
  TrashIcon,
  UndoIcon,
  UnlinkIcon,
  WholeWordIcon,
  WidthIcon,
  WorktreeIcon,
  WrapIcon,
} from "../kit";
import { PERMISSIONS } from "../agentArguments";
import { pathProblem } from "../agentText";
import { count } from "../format";
import { LEVELS, MODULES, SAFEGUARDS, SETTINGS, SHARED_DATA, SHORTCUTS, isLevel, isUsable, matchesWords, sharingKey, valueOf, withValue } from "./settingsCatalog";
import type { Level, Module, ModuleId, Overrides, Setting, SettingId, SettingValue } from "./settingsCatalog";
import { AgentRow, AllAgentsPermission } from "./AgentSettings";
import { AgentHookSettings } from "./AgentHookSettings";
import { inboxWords, InboxSettings } from "./InboxSettings";
import { ConnectionSettings } from "./ConnectionSettings";
import { PullWatchSettings } from "./PullWatchSettings";
import { UpdateSettings, type useUpdates } from "./UpdateSettings";
import { McpSettings } from "./McpSettings";
import type { Agents } from "./useAgents";
import { approveWorktreeSetup, readWorktreeSetup, savePersonalWorktreeSetup, toFailure } from "../core";
import type { WorktreeSetupConfig } from "../core";
import { inEveryLanguage, t } from "../language";

export const MODULE_ICONS: Record<ModuleId, ReactNode> = {
  updates: <RefreshIcon />,
  appearance: <ThemeIcon />,
  layout: <LayoutIcon />,
  shortcuts: <KeyboardIcon />,
  search: <CodeSearchIcon />,
  context: <LayersIcon />,
  model: <MachineIcon />,
  harness: <RulesIcon />,
  agent: <AgentIcon />,
  worktree: <WorktreeIcon />,
  mcp: <ServerIcon />,
  sharing: <ShareIcon />,
  safety: <LockIcon />,
  data: <FileIcon />,
};

const SETTING_ICONS: Record<SettingId, ReactNode> = {
  "appearance.language": <LanguageIcon />,
  "appearance.theme": <ThemeIcon />,
  "appearance.motion": <MotionIcon />,
  "appearance.code_size": <TextSizeIcon />,
  "appearance.code_wrap": <WrapIcon />,
  "layout.status_harness": <RulesIcon />,
  "layout.status_machine": <MachineIcon />,
  "search.match_case": <LetterCaseIcon />,
  "search.whole_word": <WholeWordIcon />,
  "search.regex": <RegexIcon />,
  "context.budget_tokens": <GaugeIcon />,
  "context.chunk_limit": <ListIcon />,
  "model.endpoint": <ServerIcon />,
  "harness.enabled": <RulesIcon />,
};

const OPTION_ICONS: Partial<Record<SettingId, Record<string, ReactNode>>> = {
  "appearance.theme": { system: <MonitorIcon />, light: <SunIcon />, dark: <MoonIcon /> },
  "appearance.motion": { system: <MonitorIcon />, reduce: <StillIcon /> },
};

const LEVEL_ICONS: Record<Level, ReactNode> = { local_only: <LockIcon />, standard: <ShareIcon />, extended: <LayersIcon /> };
const SHORTCUT_ICONS = [<SearchIcon />, <SettingsIcon />, <SidebarIcon />, <ChevronDownIcon />, <span className="st-flip"><ChevronDownIcon /></span>, <WidthIcon />];
const SAFEGUARD_ICONS = [<ServerIcon />, <FileLockIcon />, <EyeOffIcon />, <UnlinkIcon />];

const levelLabel = (level: Level) => LEVELS.find((item) => item.value === level)!.label;

function initialLabel(setting: Setting): string {
  if (setting.kind === "toggle") return setting.initial ? t("on") : t("offSettingsPage");
  if (setting.kind === "choice") return setting.options.find((option) => option.value === setting.initial)!.label;
  if (setting.kind === "amount") return `${count(setting.initial)} ${setting.unit}`;
  return setting.initial || setting.placeholder;
}

function SettingControl({ id, overrides, onChange }: { id: SettingId; overrides: Overrides; onChange: (id: string, value: SettingValue) => void }) {
  const domId = useId();
  const setting = SETTINGS[id] as Setting;
  const value = valueOf(overrides, id);
  const isChanged = value !== setting.initial;
  const reset = isChanged ? () => onChange(id, setting.initial) : undefined;
  const resetLabel = t("resetSettingToDefaultValue", { setting: setting.label, value: initialLabel(setting) });
  if (setting.kind === "text") {
    return <TextSetting icon={SETTING_ICONS[id]} label={setting.label} detail={setting.detail} value={value as string} placeholder={setting.placeholder} check={setting.check} resetLabel={resetLabel} onReset={reset} onChange={(next) => onChange(id, next)} />;
  }
  return (
    <SettingRow icon={SETTING_ICONS[id]} label={setting.label} labelId={`${domId}-label`} detail={setting.detail} detailId={`${domId}-detail`} resetLabel={resetLabel} onReset={reset}>
      {setting.kind === "toggle" && <Switch labelledBy={`${domId}-label`} describedBy={`${domId}-detail`} checked={value as boolean} onChange={(next) => onChange(id, next)} />}
      {setting.kind === "choice" && <SegmentedControl label={setting.label} options={setting.options.map((option) => ({ ...option, icon: OPTION_ICONS[id]?.[option.value] }))} value={value as string} onChange={(next) => onChange(id, next)} />}
      {setting.kind === "amount" && (
        <Stepper
          label={setting.label}
          describedBy={`${domId}-detail`}
          value={value as number}
          min={setting.min}
          max={setting.max}
          step={setting.step}
          unit={setting.unit}
          format={count}
          lessLabel={t("decreaseSetting", { setting: setting.label })}
          moreLabel={t("increaseSetting", { setting: setting.label })}
          onChange={(next) => onChange(id, next)}
        />
      )}
    </SettingRow>
  );
}

function SharingRow({ repo, overrides, onChange }: { repo: string; overrides: Overrides; onChange: (id: string, value: SettingValue) => void }) {
  const id = sharingKey(repo);
  const stored = overrides[id];
  const level: Level = isLevel(stored) ? stored : "local_only";
  const [wanted, setWanted] = useState<Level | null>(null);
  const rank = (item: Level) => LEVELS.findIndex((entry) => entry.value === item);
  const choose = (next: Level) => {
    if (rank(next) > rank(level)) return setWanted(next);
    setWanted(null);
    onChange(id, next);
  };
  const limit = wanted ? rank(wanted) : 0;
  return (
    <>
      <SettingRow icon={<FolderIcon />} label={repo.slice(repo.lastIndexOf("/") + 1)} detail={repo}>
        <SegmentedControl label={t("sharingLevelOfRepo", { repo })} options={LEVELS.map((item) => ({ ...item, icon: LEVEL_ICONS[item.value] }))} value={wanted ?? level} onChange={choose} />
      </SettingRow>
      {wanted && (
        <div className="st-consent" role="group" aria-label={t("confirmLevelLevel", { level: levelLabel(wanted) })}>
          <b>{t("letOtherAgentsReadThisRepo", { level: levelLabel(wanted) })}</b>
          <dl>
            <div>
              <dt>{t("shared")}</dt>
              {SHARED_DATA.filter((item) => item.from <= limit).map((item) => (
                <dd key={item.label}>{item.label}</dd>
              ))}
            </div>
            <div>
              <dt>{t("keptPrivate")}</dt>
              {SHARED_DATA.filter((item) => item.from > limit).map((item) => (
                <dd key={item.label}>{item.label}</dd>
              ))}
            </div>
          </dl>
          <p>{t("theAgentMaySendThisTo")}</p>
          <div className="st-actions">
            <Button
              icon={<CheckIcon />}
              variant="primary"
              onClick={() => {
                onChange(id, wanted);
                setWanted(null);
              }}
            >
              {t("allow")}
            </Button>
            <Button icon={<LockIcon />} onClick={() => setWanted(null)}>
              {t("keepLevelLevel", { level: levelLabel(level) })}
            </Button>
          </div>
        </div>
      )}
    </>
  );
}

function DataPanel({ overrides, onReplace }: { overrides: Overrides; onReplace: (next: Overrides) => void }) {
  const [previous, setPrevious] = useState<Overrides | null>(null);
  const [copy, setCopy] = useState<"done" | "failed" | null>(null);
  const names = Object.keys(overrides).sort();
  const unusable = names.filter((name) => !isUsable(name, overrides[name]));
  const text = JSON.stringify(Object.fromEntries(names.map((name) => [name, overrides[name]])), null, 2);
  const save = () =>
    navigator.clipboard.writeText(text).then(
      () => setCopy("done"),
      () => setCopy("failed"),
    );
  return (
    <div className="st-data">
      {names.length === 0 ? <p className="st-note">{t("everythingIsAtItsDefault")}</p> : <pre className="st-json" tabIndex={0} aria-label={t("settingsThatDifferFromTheDefault")}>{text}</pre>}
      {unusable.length > 0 && (
        <p className="fl-setting-error" role="alert">
          {t("unusableValuesSoFlowUsesThe")} <code>{unusable.join(", ")}</code>{t("theOldValuesAreKept")}
        </p>
      )}
      <div className="st-actions">
        {names.length > 0 && (
          <>
            <Button icon={copy === "done" ? <CheckIcon /> : <CopyIcon />} onClick={save}>
              {t("copySettingsPage")}
            </Button>
            <Button
              icon={<RefreshIcon />}
              variant="danger"
              className="st-danger"
              onClick={() => {
                setPrevious(overrides);
                setCopy(null);
                onReplace({});
              }}
            >
              {t("resetAllToDefault")}
            </Button>
          </>
        )}
        {previous && names.length === 0 && (
          <Button
            icon={<UndoIcon />}
            onClick={() => {
              onReplace(previous);
              setPrevious(null);
            }}
          >
            {t("undo")}
          </Button>
        )}
        <span className="st-note" role="status">
          {copy === "done" && t("copiedSettingsPage")}
          {copy === "failed" && t("theBrowserBlockedCopyingSelectThe")}
          {previous && names.length === 0 && t("resetCountSettingsToDefault", { count: count(Object.keys(previous).length) })}
        </span>
      </div>
    </div>
  );
}

interface SettingsPageProps {
  updates: ReturnType<typeof useUpdates>;
  module: ModuleId;
  onModule: (module: ModuleId) => void;
  overrides: Overrides;
  onOverrides: (next: Overrides) => void;
  repos: string[];
  onResetLayout: () => void;
  agents: Agents;
}

function WorktreeSetupRows({ repo }: { repo: string }) {
  const [config, setConfig] = useState<WorktreeSetupConfig | null>();
  const [draft, setDraft] = useState<WorktreeSetupConfig | null>(null);
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let current = true;
    void readWorktreeSetup(repo).then((value) => { if (current) { setConfig(value); setDraft(value); } }).catch((reason: unknown) => { if (current) setError(toFailure(reason).error.message); });
    return () => { current = false; };
  }, [repo]);

  const approve = async (shown: WorktreeSetupConfig) => {
    setBusy(true);
    try {
      setConfig(await approveWorktreeSetup(repo, shown));
      setError(undefined);
    } catch (reason) {
      setError(toFailure(reason).error.message);
    } finally {
      setBusy(false);
    }
  };

  const save = async (value: WorktreeSetupConfig) => {
    setBusy(true);
    try {
      const next = await savePersonalWorktreeSetup(repo, { setup: value.setup, archive: value.archive, copy: value.copy, shared: value.shared, startup: value.startup });
      setConfig(next);
      setDraft(next);
      setError(undefined);
    } catch (reason) {
      setError(toFailure(reason).error.message);
    } finally {
      setBusy(false);
    }
  };

  const update = (change: Partial<WorktreeSetupConfig>) => setDraft((value) => value ? { ...value, ...change } : value);

  const name = repo.split("/").filter(Boolean).at(-1) ?? repo;
  if (error) return <div className="fl-setting-group" aria-label={`Worktree ${name}`}><h3>{name}</h3><p className="st-note" role="alert">{t("cannotReadTheWorktreeConfigurationError", { error })}</p></div>;
  if (config === undefined) return <div className="fl-setting-group" aria-label={`Worktree ${name}`}><h3>{name}</h3><p className="st-note">{t("readingHistoryDialog")}</p></div>;
  if (config === null) return <div className="fl-setting-group" aria-label={`Worktree ${name}`}><h3>{name}</h3><p className="st-note st-none">{t("noWorktreeConfiguration")}</p><div className="st-actions"><Button icon={<SettingsIcon />} disabled={busy} onClick={() => void save({ setup: null, archive: null, copy: [], shared: [], startup: "wait", source: "personal", approved: false })}>{t("addPersonalSettings")}</Button></div></div>;
  const value = (text: string) => <span className="fl-setting-value" data-code>{text || "—"}</span>;
  return (
    <div className="fl-setting-group" aria-label={`Worktree ${name}`}>
      <h3>{name}<small>{config.source === "repo" ? t("fileInRepo") : t("personalSettings")}</small></h3>
      {config.source === "repo" && <SettingRow icon={<LockIcon />} label={t("commandsFromTheRepo")} detail={config.approved ? t("approved") : t("needApprovalBeforeTheFirstRun")}>
        <Button icon={<CheckIcon />} disabled={config.approved || busy} onClick={() => void approve(config)}>{t("approve")}</Button>
      </SettingRow>}
      {config.source === "personal" && draft ? <>
        <SettingRow icon={<TerminalIcon />} label="Setup"><input aria-label="Setup" className="fl-field" value={draft.setup ?? ""} onChange={(event) => update({ setup: event.target.value || null })} /></SettingRow>
        <SettingRow icon={<TrashIcon />} label="Archive"><input aria-label="Archive" className="fl-field" value={draft.archive ?? ""} onChange={(event) => update({ archive: event.target.value || null })} /></SettingRow>
        <SettingRow icon={<CopyIcon />} label={t("copyFiles")} detail={t("relativePathsSeparatedByCommas")}><input aria-label={t("copyFiles")} className="fl-field" value={draft.copy.join(", ")} onChange={(event) => update({ copy: event.target.value.split(",").map((item) => item.trim()).filter(Boolean) })} /></SettingRow>
        <SettingRow icon={<LayersIcon />} label={t("sharedFolders")} detail={t("relativePathsSeparatedByCommas")}><input aria-label={t("sharedFolders")} className="fl-field" value={draft.shared.join(", ")} onChange={(event) => update({ shared: event.target.value.split(",").map((item) => item.trim()).filter(Boolean) })} /></SettingRow>
        <SettingRow icon={<TerminalIcon />} label={t("agentStart")}><select aria-label={t("agentStart")} className="fl-field" value={draft.startup} onChange={(event) => update({ startup: event.target.value as "wait" | "now" })}><option value="wait">{t("waitForSetup")}</option><option value="now">{t("startImmediately")}</option></select></SettingRow>
        <div className="st-actions"><Button icon={<CheckIcon />} disabled={busy || draft === config} onClick={() => void save(draft)}>{t("savePersonalSettings")}</Button></div>
      </> : <>
        <SettingRow icon={<TerminalIcon />} label="Setup" detail={t("startStartup", { startup: config.startup })}>{value(config.setup ?? "")}</SettingRow>
        <SettingRow icon={<TrashIcon />} label="Archive">{value(config.archive ?? "")}</SettingRow>
        <SettingRow icon={<CopyIcon />} label={t("copyFiles")}>{value(config.copy.join(", "))}</SettingRow>
        <SettingRow icon={<LayersIcon />} label={t("sharedFolders")}>{value(config.shared.join(", "))}</SettingRow>
        {config.source === "repo" && <div className="st-actions"><Button icon={<SettingsIcon />} disabled={busy} onClick={() => void save(config)}>{t("usePersonalSettings")}</Button></div>}
      </>}
    </div>
  );
}

export function SettingsPage({ updates, module, onModule, overrides, onOverrides, repos, onResetLayout, agents }: SettingsPageProps) {
  const [query, setQuery] = useState("");
  const panel = useRef<HTMLDivElement>(null);
  const isSearching = query.trim() !== "";
  const change = (id: string, value: SettingValue) => onOverrides(withValue(overrides, id, value));

  useEffect(() => {
    setQuery("");
    panel.current?.scrollTo({ top: 0 });
  }, [module]);

  const rowsOf = (item: Module): { key: string; text: (string | undefined)[]; node: ReactNode }[] => {
    if (item.id === "shortcuts") {
      return SHORTCUTS.map((entry, index) => ({
        key: entry.label,
        text: [entry.label, ...entry.keys],
        node: (
          <SettingRow icon={SHORTCUT_ICONS[index] ?? <KeyboardIcon />} label={entry.label}>
            {entry.keys.map((key) => (
              <Kbd key={key}>{key}</Kbd>
            ))}
          </SettingRow>
        ),
      }));
    }
    if (item.id === "sharing" && repos.length === 0) return [{ key: "none", text: [item.title], node: <p className="st-note st-none">{t("openAFolderToSetIts")}</p> }];
    if (item.id === "sharing") return repos.map((repo) => ({ key: repo, text: [repo], node: <SharingRow repo={repo} overrides={overrides} onChange={change} /> }));
    if (item.id === "safety") {
      return SAFEGUARDS.map((entry, index) => ({
        key: entry.label,
        text: [entry.label, entry.detail],
        node: (
          <SettingRow icon={SAFEGUARD_ICONS[index]} label={entry.label} detail={entry.detail}>
            <span className="st-locked">
              <LockIcon />
              {t("alwaysOn")}
            </span>
          </SettingRow>
        ),
      }));
    }
    if (item.id === "updates") return [{ key: "updates", text: [t("checkNow"), "github.com", t("newVersionSettingsPage")], node: <UpdateSettings {...updates} /> }, { key: "pull-watch", text: [t("watchPrAndCi"), "github.com", "pull request check"], node: <PullWatchSettings /> }, { key: "connection", text: [t("measureTheConnection"), t("latency"), "ping", "1.1.1.1"], node: <ConnectionSettings /> }];
    if (item.id === "mcp") return [{ key: "mcp", text: [item.title], node: <McpSettings directory={agents.directory} /> }];
    if (item.id === "data") return [{ key: "data", text: [item.title], node: <DataPanel overrides={overrides} onReplace={onOverrides} /> }];
    if (item.id === "worktree") return repos.map((repo) => ({
      key: `worktree:${repo}`,
      text: [repo, "setup", "archive", "copy", "shared"],
      node: <WorktreeSetupRows repo={repo} />,
    }));
    if (item.id === "agent") {
      const { agents: listed = [], permission, pathError, directory } = agents;
      return [
        ...(pathError ? [{ key: "path", text: ["PATH"], node: <SettingRow icon={<TerminalIcon />} label="PATH" error={`${pathProblem()}: ${pathError.message}`} /> }] : []),
        ...(permission ? [{ key: "permission", text: [t("permissionForAllAgents"), ...PERMISSIONS.map(({ label }) => label)], node: <AllAgentsPermission permission={permission} onSave={agents.saveLaunch} /> }] : []),
        { key: "hooks", text: [t("statusHooks"), "Claude Code", "Codex"], node: <AgentHookSettings /> },
        ...listed.map((agent) => ({
          key: `agent:${agent.name}`,
          text: [agent.name, agent.provider, t("commandModelEffortPermissionArgumentsEnvironment")],
          node: <AgentRow agent={agent} allAgents={permission!} onToggle={(name, enabled) => void agents.toggle(name, enabled)} onSave={agents.saveLaunch} onRefresh={agents.refreshModels} />,
        })),
        {
          key: "worktree-directory",
          text: [t("worktreeFolder")],
          node: (
            <SettingRow icon={<WorktreeIcon />} label={t("worktreeFolder")} detail={directory ?? t("notChosen")}>
              <Button icon={<FolderIcon />} onClick={() => void agents.chooseDirectory()}>
                {t("chooseFolder")}
              </Button>
            </SettingRow>
          ),
        },
      ];
    }
    const rows = item.settings.map((id) => {
      const setting = SETTINGS[id] as Setting;
      return { key: id as string, text: [setting.label, setting.detail, setting.keywords, id], node: <SettingControl id={id} overrides={overrides} onChange={change} /> as ReactNode };
    });
    if (item.id === "appearance") rows.push({ key: "inbox", text: inboxWords(), node: <InboxSettings folder={repos[0]} /> });
    if (item.id === "layout") {
      rows.push({
        key: "layout.reset",
        text: [t("panelSizes"), t("sidebarColumn")],
        node: (
          <SettingRow icon={<WidthIcon />} label={t("panelSizes")} detail={t("sidebarRightPanelAndBottomPanel")}>
            <Button icon={<UndoIcon />} onClick={onResetLayout}>
              {t("resetSettingsPage")}
            </Button>
          </SettingRow>
        ),
      });
    }
    return rows;
  };

  const words = isSearching ? inEveryLanguage(() => MODULES.map((item) => ({ title: item.title, keywords: item.keywords, rows: rowsOf(item).map(({ text }) => text) }))) : [];
  const shown = MODULES.map((item, at) => {
    const rows = rowsOf(item);
    if (!isSearching) return { item, rows: item.id === module ? rows : [] };
    const known = words.map((modules) => modules[at]!);
    if (matchesWords(query, ...known.flatMap(({ title, keywords }) => [title, keywords]))) return { item, rows };
    return { item, rows: rows.filter((_, index) => matchesWords(query, ...known.flatMap(({ title, rows: texts }) => [title, ...texts[index]!]))) };
  }).filter((entry) => entry.rows.length > 0);

  const changedIn = (item: Module) => (item.id === "sharing" ? repos.filter((repo) => isUsable(sharingKey(repo), overrides[sharingKey(repo)])).length : item.settings.filter((id) => valueOf(overrides, id) !== SETTINGS[id].initial).length);
  const groups = [...new Set(MODULES.map((item) => item.group))];

  return (
    <div className="st-page">
      <nav className="fl-card st-modules" aria-label={t("settingsSections")}>
        <div className="fl-search" role="search">
          <label>
            <SearchIcon />
            <input
              type="search"
              aria-label={t("searchSettings")}
              placeholder={t("searchSettings")}
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              onKeyDown={(event) => event.key === "Escape" && setQuery("")}
            />
          </label>
        </div>
        {groups.map((group) => (
          <section key={group} className="fl-sidebar-section" aria-label={group}>
            <h2>{group}</h2>
            {MODULES.filter((item) => item.group === group).map((item) => {
              const changed = changedIn(item);
              const note = changed > 0 ? t("countSettingsDifferFromTheDefault", { count: changed }) : undefined;
              return (
                <button
                  key={item.id}
                  type="button"
                  className="fl-sidebar-item"
                  aria-current={!isSearching && item.id === module ? "page" : undefined}
                  aria-label={note ? `${item.title}, ${note}` : item.title}
                  data-tip={note}
                  onClick={() => {
                    setQuery("");
                    onModule(item.id);
                  }}
                >
                  {MODULE_ICONS[item.id]}
                  <span>{item.title}</span>
                  {changed > 0 && <b className="fl-count">{changed}</b>}
                </button>
              );
            })}
          </section>
        ))}
      </nav>
      <div className="fl-card st-panel" ref={panel}>
        {(isSearching || module !== "mcp") && <p className="st-note st-sample">{t("contextAndMcpSharingStillUse")}</p>}
        {isSearching && shown.length === 0 && <p className="st-note st-none">{t("noSettingsMatchQuery", { query: query.trim() })}</p>}
        {shown.map(({ item, rows }) => (
          <section key={item.id} className="st-section" aria-labelledby={`st-${item.id}`}>
            <header>
              <span className="st-module-icon">{MODULE_ICONS[item.id]}</span>
              <div>
                <h2 id={`st-${item.id}`}>{item.title}</h2>
                {item.id !== "mcp" && <p>{item.detail}</p>}
              </div>
            </header>
            <div className="st-rows">
              {rows.map((row) => (
                <div key={row.key}>{row.node}</div>
              ))}
            </div>
          </section>
        ))}
      </div>
    </div>
  );
}
