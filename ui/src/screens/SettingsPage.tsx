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
import { PATH_PROBLEM } from "../agentText";
import { count } from "../format";
import { LEVELS, MODULES, SAFEGUARDS, SETTINGS, SHARED_DATA, SHORTCUTS, isLevel, isUsable, matchesWords, sharingKey, valueOf, withValue } from "./settingsCatalog";
import type { Level, Module, ModuleId, Overrides, Setting, SettingId, SettingValue } from "./settingsCatalog";
import { AgentRow, AllAgentsPermission } from "./AgentSettings";
import { AgentHookSettings } from "./AgentHookSettings";
import { INBOX_WORDS, InboxSettings } from "./InboxSettings";
import { PullWatchSettings } from "./PullWatchSettings";
import { UpdateSettings, type useUpdates } from "./UpdateSettings";
import { McpSettings } from "./McpSettings";
import type { Agents } from "./useAgents";
import { approveWorktreeSetup, readWorktreeSetup, savePersonalWorktreeSetup, toFailure } from "../core";
import type { WorktreeSetupConfig } from "../core";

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
  if (setting.kind === "toggle") return setting.initial ? "Bật" : "Tắt";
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
  const resetLabel = `Đưa ${setting.label} về mặc định: ${initialLabel(setting)}`;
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
          lessLabel={`Giảm ${setting.label}`}
          moreLabel={`Tăng ${setting.label}`}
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
        <SegmentedControl label={`Mức chia sẻ của ${repo}`} options={LEVELS.map((item) => ({ ...item, icon: LEVEL_ICONS[item.value] }))} value={wanted ?? level} onChange={choose} />
      </SettingRow>
      {wanted && (
        <div className="st-consent" role="group" aria-label={`Xác nhận mức ${levelLabel(wanted)}`}>
          <b>Cho agent khác đọc repo này ở mức {levelLabel(wanted)}?</b>
          <dl>
            <div>
              <dt>Được chia sẻ</dt>
              {SHARED_DATA.filter((item) => item.from <= limit).map((item) => (
                <dd key={item.label}>{item.label}</dd>
              ))}
            </div>
            <div>
              <dt>Vẫn giữ lại</dt>
              {SHARED_DATA.filter((item) => item.from > limit).map((item) => (
                <dd key={item.label}>{item.label}</dd>
              ))}
            </div>
          </dl>
          <p>Agent có thể chuyển phần này lên mây và FLOW không thu lại được bản đã giao. Bộ lọc bí mật có thể sót.</p>
          <div className="st-actions">
            <Button
              icon={<CheckIcon />}
              variant="primary"
              onClick={() => {
                onChange(id, wanted);
                setWanted(null);
              }}
            >
              Cho phép
            </Button>
            <Button icon={<LockIcon />} onClick={() => setWanted(null)}>
              Giữ mức {levelLabel(level)}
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
      {names.length === 0 ? <p className="st-note">Mọi mục đang ở mặc định.</p> : <pre className="st-json" tabIndex={0} aria-label="Các mục khác mặc định">{text}</pre>}
      {unusable.length > 0 && (
        <p className="fl-setting-error" role="alert">
          Giá trị không dùng được nên FLOW đang lấy mặc định: <code>{unusable.join(", ")}</code>. Giá trị cũ vẫn được giữ.
        </p>
      )}
      <div className="st-actions">
        {names.length > 0 && (
          <>
            <Button icon={copy === "done" ? <CheckIcon /> : <CopyIcon />} onClick={save}>
              Chép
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
              Đưa tất cả về mặc định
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
            Hoàn tác
          </Button>
        )}
        <span className="st-note" role="status">
          {copy === "done" && "Đã chép."}
          {copy === "failed" && "Trình duyệt không cho chép. Chọn phần chữ ở trên rồi chép tay."}
          {previous && names.length === 0 && `Đã đưa ${count(Object.keys(previous).length)} mục về mặc định.`}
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
  if (error) return <div className="fl-setting-group" aria-label={`Worktree ${name}`}><h3>{name}</h3><p className="st-note" role="alert">Không đọc được cấu hình worktree: {error}</p></div>;
  if (config === undefined) return <div className="fl-setting-group" aria-label={`Worktree ${name}`}><h3>{name}</h3><p className="st-note">Đang đọc</p></div>;
  if (config === null) return <div className="fl-setting-group" aria-label={`Worktree ${name}`}><h3>{name}</h3><p className="st-note st-none">Không có cấu hình worktree</p><div className="st-actions"><Button icon={<SettingsIcon />} disabled={busy} onClick={() => void save({ setup: null, archive: null, copy: [], shared: [], startup: "wait", source: "personal", approved: false })}>Thêm cài đặt cá nhân</Button></div></div>;
  const value = (text: string) => <span className="fl-setting-value" data-code>{text || "—"}</span>;
  return (
    <div className="fl-setting-group" aria-label={`Worktree ${name}`}>
      <h3>{name}<small>{config.source === "repo" ? "Tệp trong repo" : "Cài đặt cá nhân"}</small></h3>
      {config.source === "repo" && <SettingRow icon={<LockIcon />} label="Lệnh từ repo" detail={config.approved ? "Đã duyệt" : "Cần duyệt trước lần chạy đầu"}>
        <Button icon={<CheckIcon />} disabled={config.approved || busy} onClick={() => void approve(config)}>Duyệt</Button>
      </SettingRow>}
      {config.source === "personal" && draft ? <>
        <SettingRow icon={<TerminalIcon />} label="Setup"><input aria-label="Setup" className="fl-field" value={draft.setup ?? ""} onChange={(event) => update({ setup: event.target.value || null })} /></SettingRow>
        <SettingRow icon={<TrashIcon />} label="Archive"><input aria-label="Archive" className="fl-field" value={draft.archive ?? ""} onChange={(event) => update({ archive: event.target.value || null })} /></SettingRow>
        <SettingRow icon={<CopyIcon />} label="Chép tệp" detail="Đường dẫn tương đối, phân cách bằng dấu phẩy"><input aria-label="Chép tệp" className="fl-field" value={draft.copy.join(", ")} onChange={(event) => update({ copy: event.target.value.split(",").map((item) => item.trim()).filter(Boolean) })} /></SettingRow>
        <SettingRow icon={<LayersIcon />} label="Thư mục dùng chung" detail="Đường dẫn tương đối, phân cách bằng dấu phẩy"><input aria-label="Thư mục dùng chung" className="fl-field" value={draft.shared.join(", ")} onChange={(event) => update({ shared: event.target.value.split(",").map((item) => item.trim()).filter(Boolean) })} /></SettingRow>
        <SettingRow icon={<TerminalIcon />} label="Khởi động agent"><select aria-label="Khởi động agent" className="fl-field" value={draft.startup} onChange={(event) => update({ startup: event.target.value as "wait" | "now" })}><option value="wait">Chờ setup xong</option><option value="now">Chạy ngay</option></select></SettingRow>
        <div className="st-actions"><Button icon={<CheckIcon />} disabled={busy || draft === config} onClick={() => void save(draft)}>Lưu cài đặt cá nhân</Button></div>
      </> : <>
        <SettingRow icon={<TerminalIcon />} label="Setup" detail={`Khởi động: ${config.startup}`}>{value(config.setup ?? "")}</SettingRow>
        <SettingRow icon={<TrashIcon />} label="Archive">{value(config.archive ?? "")}</SettingRow>
        <SettingRow icon={<CopyIcon />} label="Chép tệp">{value(config.copy.join(", "))}</SettingRow>
        <SettingRow icon={<LayersIcon />} label="Thư mục dùng chung">{value(config.shared.join(", "))}</SettingRow>
        {config.source === "repo" && <div className="st-actions"><Button icon={<SettingsIcon />} disabled={busy} onClick={() => void save(config)}>Dùng cài đặt cá nhân</Button></div>}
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
    if (item.id === "sharing" && repos.length === 0) return [{ key: "none", text: [item.title], node: <p className="st-note st-none">Mở một thư mục để đặt mức chia sẻ cho nó.</p> }];
    if (item.id === "sharing") return repos.map((repo) => ({ key: repo, text: [repo], node: <SharingRow repo={repo} overrides={overrides} onChange={change} /> }));
    if (item.id === "safety") {
      return SAFEGUARDS.map((entry, index) => ({
        key: entry.label,
        text: [entry.label, entry.detail],
        node: (
          <SettingRow icon={SAFEGUARD_ICONS[index]} label={entry.label} detail={entry.detail}>
            <span className="st-locked">
              <LockIcon />
              Luôn bật
            </span>
          </SettingRow>
        ),
      }));
    }
    if (item.id === "updates") return [{ key: "updates", text: ["Kiểm tra ngay", "github.com", "bản mới"], node: <UpdateSettings {...updates} /> }, { key: "pull-watch", text: ["Tự đọc PR và CI", "github.com", "pull request check"], node: <PullWatchSettings /> }];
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
        ...(pathError ? [{ key: "path", text: ["PATH"], node: <SettingRow icon={<TerminalIcon />} label="PATH" error={`${PATH_PROBLEM}: ${pathError.message}`} /> }] : []),
        ...(permission ? [{ key: "permission", text: ["Quyền của mọi agent", ...PERMISSIONS.map(({ label }) => label)], node: <AllAgentsPermission permission={permission} onSave={agents.saveLaunch} /> }] : []),
        { key: "hooks", text: ["Hooks trạng thái", "Claude Code", "Codex"], node: <AgentHookSettings /> },
        ...listed.map((agent) => ({
          key: `agent:${agent.name}`,
          text: [agent.name, agent.provider, "lệnh model effort quyền tham số môi trường"],
          node: <AgentRow agent={agent} allAgents={permission!} onToggle={(name, enabled) => void agents.toggle(name, enabled)} onSave={agents.saveLaunch} onRefresh={agents.refreshModels} />,
        })),
        {
          key: "worktree-directory",
          text: ["Thư mục worktree"],
          node: (
            <SettingRow icon={<WorktreeIcon />} label="Thư mục worktree" detail={directory ?? "Chưa chọn"}>
              <Button icon={<FolderIcon />} onClick={() => void agents.chooseDirectory()}>
                Chọn thư mục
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
    if (item.id === "appearance") rows.push({ key: "inbox", text: INBOX_WORDS, node: <InboxSettings folder={repos[0]} /> });
    if (item.id === "layout") {
      rows.push({
        key: "layout.reset",
        text: ["Độ rộng các vùng", "thanh bên cột"],
        node: (
          <SettingRow icon={<WidthIcon />} label="Độ rộng các vùng" detail="Thanh bên, khung bên phải và khung dưới.">
            <Button icon={<UndoIcon />} onClick={onResetLayout}>
              Về ban đầu
            </Button>
          </SettingRow>
        ),
      });
    }
    return rows;
  };

  const shown = MODULES.map((item) => {
    const rows = rowsOf(item);
    if (!isSearching) return { item, rows: item.id === module ? rows : [] };
    if (matchesWords(query, item.title, item.keywords)) return { item, rows };
    return { item, rows: rows.filter((row) => matchesWords(query, item.title, ...row.text)) };
  }).filter((entry) => entry.rows.length > 0);

  const changedIn = (item: Module) => (item.id === "sharing" ? repos.filter((repo) => isUsable(sharingKey(repo), overrides[sharingKey(repo)])).length : item.settings.filter((id) => valueOf(overrides, id) !== SETTINGS[id].initial).length);
  const groups = [...new Set(MODULES.map((item) => item.group))];

  return (
    <div className="st-page">
      <nav className="fl-card st-modules" aria-label="Các module cài đặt">
        <div className="fl-search" role="search">
          <label>
            <SearchIcon />
            <input
              type="search"
              aria-label="Tìm cài đặt"
              placeholder="Tìm cài đặt"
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
              const note = changed > 0 ? `${changed} mục khác mặc định` : undefined;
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
        {(isSearching || module !== "mcp") && <p className="st-note st-sample">Ngữ cảnh và Chia sẻ qua MCP còn là dữ liệu mẫu, chưa nối với lõi.</p>}
        {isSearching && shown.length === 0 && <p className="st-note st-none">Không có cài đặt nào khớp “{query.trim()}”.</p>}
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
