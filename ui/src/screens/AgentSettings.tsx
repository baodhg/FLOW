import { useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import { PERMISSIONS, agentChange, argumentGroups, argumentNotes, environmentNotes, modelChoices, modelNotes, permissionLabel, splitArguments, splitVariables, withoutGroup } from "../agentArguments";
import type { AgentEdit } from "../agentArguments";
import { agentNote } from "../agentText";
import type { AgentChange, AgentChoice, ConfiguredAgent, Permission } from "../core";
import { AgentBrandIcon, AskIcon, Button, CheckIcon, ChevronDownIcon, CloseIcon, GaugeIcon, IconButton, LayersIcon, MachineIcon, MenuButton, SettingRow, Switch, UndoIcon, UnlinkIcon } from "../kit";
import type { MenuItem } from "../kit";
import { ProviderMark } from "./AgentParts";
import { currentLocale, labels, t } from "../language";

type SaveLaunch = (change: AgentChange) => Promise<string | undefined>;

const INHERITED = "inherited";
const AGENT_DEFAULT = "default";
const PERMISSION_ICONS: Record<Permission, ReactNode> = { ask: <AskIcon />, auto: <CheckIcon />, full_access: <UnlinkIcon /> };
const NOTES: Record<AgentChoice, string> = labels({ permission: "permissionIsSetInArguments", model: "modelIsSetInArguments", effort: "effortIsSetInArguments" });

const permissionItems = (chosen: Permission | null): MenuItem[] =>
  PERMISSIONS.map(({ value, label }) => ({ id: value, label, icon: PERMISSION_ICONS[value], checked: value === chosen, isDanger: value === "full_access" }));

function useSaving(onSave: SaveLaunch) {
  const [problem, setProblem] = useState<string>();
  const isBusy = useRef(false);
  const save = async (change: AgentChange) => {
    if (isBusy.current) return;
    isBusy.current = true;
    setProblem(await onSave(change));
    isBusy.current = false;
  };
  return { problem, save };
}

const unsaved = (problem: string | undefined) => (problem === undefined ? undefined : t("notSavedProblem", { problem }));

export function AllAgentsPermission({ permission, onSave }: { permission: Permission; onSave: SaveLaunch }) {
  const { problem, save } = useSaving(onSave);
  return (
    <SettingRow icon={<LayersIcon />} label={t("permissionForAllAgents")} error={unsaved(problem)}>
      <PermissionMenu label={t("permissionForAllAgents")} text={permissionLabel(permission)} shown={permission} items={permissionItems(permission)} onPick={(id) => void save({ kind: "all_agents", permission: id as Permission })} />
    </SettingRow>
  );
}

function PermissionMenu({ label, text, shown, items, disabled, onPick }: { label: string; text: string; shown: Permission; items: MenuItem[]; disabled?: boolean; onPick: (id: string) => void }) {
  return (
    <MenuButton label={`${label}: ${text}`} className="fl-scope st-pick" items={items} disabled={disabled} onPick={onPick}>
      {PERMISSION_ICONS[shown]}
      <b data-danger={shown === "full_access" || undefined}>{text}</b>
      <ChevronDownIcon />
    </MenuButton>
  );
}

function ValueMenu({ label, icon, value, values, disabled, onPick }: { label: string; icon: ReactNode; value: string | null; values: string[]; disabled: boolean; onPick: (value: string | null) => void }) {
  const known = values;
  const text = value ?? t("agentDefault");
  const items = [{ id: AGENT_DEFAULT, label: t("agentDefault"), icon, checked: value === null }, ...known.map((item) => ({ id: `value:${item}`, label: item, icon, checked: item === value }))];
  return (
    <MenuButton label={`${label}: ${text}`} className="fl-scope st-pick" items={items} disabled={disabled} onPick={(id) => onPick(id === AGENT_DEFAULT ? null : id.slice("value:".length))}>
      {icon}
      <b>{text}</b>
      <ChevronDownIcon />
    </MenuButton>
  );
}

export function Field({ label, resetLabel, onReset, notes, children }: { label: string; resetLabel?: string; onReset?: () => void; notes?: string[]; children: ReactNode }) {
  return (
    <div className="st-field">
      <span>{label}</span>
      <div>
        {children}
        {notes?.map((note) => <small key={note}>{note}</small>)}
      </div>
      {resetLabel && (
        <IconButton label={resetLabel} className="fl-setting-reset" disabled={!onReset} onClick={onReset}>
          <UndoIcon />
        </IconButton>
      )}
    </div>
  );
}

function useDraft(initial: string, commit: (text: string) => string | undefined | Promise<void>) {
  const [draft, setDraft] = useState<string>();
  const [problem, setProblem] = useState<string>();
  const isCommitting = useRef(false);
  const drop = () => {
    setDraft(undefined);
    setProblem(undefined);
  };
  const finish = async () => {
    if (draft === undefined || isCommitting.current) return;
    if (draft.trim() === initial) return drop();
    const outcome = commit(draft.trim());
    if (outcome === undefined || typeof outcome === "string") return setProblem(outcome);
    isCommitting.current = true;
    await outcome;
    isCommitting.current = false;
    drop();
  };
  return {
    problem,
    input: {
      value: draft ?? initial,
      spellCheck: false,
      autoCapitalize: "off",
      autoCorrect: "off",
      autoComplete: "off",
      "aria-invalid": problem ? true : undefined,
      onChange: (event: { target: HTMLInputElement }) => {
        setDraft(event.target.value);
        setProblem(undefined);
      },
      onBlur: (event: { target: HTMLInputElement }) => {
        if (document.activeElement !== event.target) void finish();
      },
      onKeyDown: (event: { key: string }) => {
        if (event.key === "Enter") void finish();
        if (event.key === "Escape") drop();
      },
    },
  };
}

interface Chip {
  key: string;
  text: string;
  isDanger?: boolean;
  tip?: string;
  onRemove?: () => void;
}

export function Chips({ label, placeholder, chips, onAdd }: { label: string; placeholder: string; chips: Chip[]; onAdd: (text: string) => string | undefined | Promise<void> }) {
  const { input, problem } = useDraft("", onAdd);
  const field = useRef<HTMLInputElement>(null);
  return (
    <>
      <div className="st-chips" onClick={(event) => event.target === event.currentTarget && field.current?.focus()}>
        {chips.map((chip) => (
          <span key={chip.key} className="st-chip" data-danger={chip.isDanger || undefined} data-tip={chip.tip}>
            <code>{chip.text}</code>
            {chip.onRemove && (
              <button type="button" aria-label={t("removeArgument", { argument: chip.text })} onClick={chip.onRemove}>
                <CloseIcon />
              </button>
            )}
          </span>
        ))}
        <input ref={field} aria-label={label} placeholder={chips.length === 0 ? placeholder : undefined} {...input} />
      </div>
      {problem && (
        <small className="fl-setting-error" role="alert">
          {problem}
        </small>
      )}
    </>
  );
}

const DEFAULT_CHOICE: Record<AgentChoice, AgentEdit> = { permission: { permission: "ask" }, model: { model: null }, effort: { effort: null } };

function AgentFields({ agent, allAgents, onEdit, onRefresh, refreshing }: { agent: ConfiguredAgent; allAgents: Permission; onEdit: (edit: AgentEdit) => Promise<void>; onRefresh: () => Promise<void>; refreshing: boolean }) {
  const { choices, default_program: initial } = agent;
  const { efforts, fast } = modelChoices(agent);
  const speed = agent.speed ?? "inherit";
  const command = useDraft(agent.program, (program) => onEdit({ program: program || (initial ?? agent.program) }));
  const isSet = (choice: AgentChoice) => agent.set_by_arguments.includes(choice);
  const shown = agent.permission ?? allAgents;
  const { environment } = agentChange(agent, {}) as Extract<AgentChange, { kind: "agent" }>;
  const edit = (change: AgentEdit) => void onEdit(change);
  const addArguments = (text: string) => {
    const { words, problem } = splitArguments(text);
    return problem ?? onEdit({ arguments: [...agent.arguments, ...words!] });
  };
  const addVariables = (text: string) => {
    const { variables, problem } = splitVariables(text);
    if (problem !== undefined) return problem;
    return onEdit({ environment: [...new Map([...environment, ...variables].map((variable) => [variable.name, variable])).values()] });
  };
  const chips: Chip[] = [
    ...(agent.desk_sandbox === null ? [] : [{ key: "sandbox", text: agent.desk_sandbox, tip: t("sandboxedByDesk") }]),
    ...agent.added.map(({ choice, text }) => ({ key: choice, text, isDanger: choice === "permission" && agent.is_unrestricted, onRemove: choice === "permission" && shown === "ask" ? undefined : () => edit(DEFAULT_CHOICE[choice]) })),
    ...argumentGroups(agent.arguments).map((group) => ({ key: `${group.from}:${group.text}`, text: group.text, onRemove: () => edit({ arguments: withoutGroup(agent.arguments, group) }) })),
  ];
  return (
    <div className="st-fields">
      <Field label={t("command")} resetLabel={initial === null ? undefined : t("resetCommandCommand", { command: initial })} onReset={initial === null || initial === agent.program ? undefined : () => edit({ program: initial })}>
        <input className="fl-field" aria-label={t("commandForAgent", { agent: agent.name })} {...command.input} />
      </Field>
      {choices && (
        <>
          <Field label="Model" notes={[...modelNotes(agent), ...(agent.effort || speed === "fast" ? [t("changingTheModelResetsAnIncompatible")] : []), ...(isSet("model") ? [NOTES.model] : [])]}>
            <div className="st-model-choice">
              <ValueMenu label="Model" icon={<MachineIcon />} value={agent.model} values={choices.models} disabled={isSet("model")} onPick={(model) => edit({ model })} />
              <Button icon={<UndoIcon />} disabled={refreshing} onClick={() => void onRefresh()}>{refreshing ? t("fetchingAgentSettings") : t("refresh")}</Button>
            </div>
            <small>{t("sourceSourceRefreshed", { source: agent.model_catalog_source, refreshed: agent.model_catalog_refreshed_at_ms === null ? "" : ` · ${new Date(agent.model_catalog_refreshed_at_ms).toLocaleString(currentLocale())}` })}</small>
            {agent.model_catalog_error && <small className="fl-setting-error" role="status">{t("cannotRefreshError", { error: agent.model_catalog_error })}</small>}
          </Field>
          {agent.selection_error && <small className="fl-setting-error" role="alert">{agent.selection_error}</small>}
          {(efforts.length > 0 || agent.effort !== null) && (
            <Field label="Effort" notes={isSet("effort") ? [NOTES.effort] : undefined}>
              <ValueMenu label="Effort" icon={<GaugeIcon />} value={agent.effort} values={efforts} disabled={isSet("effort")} onPick={(effort) => edit({ effort })} />
            </Field>
          )}
          {(agent.family === "codex" || agent.family === "claude") && (
            <Field label={t("speed")} notes={!fast ? [t("turnOnFastOnlyWhenThe")] : undefined}>
              <ValueMenu label={t("speed")} icon={<GaugeIcon />} value={speed === "inherit" ? null : speed === "fast" ? t("fast") : t("standard")}
                values={fast ? [t("standard"), t("fast")] : [t("standard")]} disabled={false}
                onPick={(value) => edit({ speed: value === null ? "inherit" : value === t("fast") ? "fast" : "standard" })} />
            </Field>
          )}
          <Field label={t("permission")} notes={isSet("permission") ? [NOTES.permission] : undefined}>
            <PermissionMenu
              label={t("permission")}
              text={agent.permission ? permissionLabel(agent.permission) : t("sameAsAllAgents")}
              shown={shown}
              disabled={isSet("permission")}
              items={[{ id: INHERITED, label: t("sameAsAllAgents"), icon: <LayersIcon />, badge: permissionLabel(allAgents), checked: agent.permission === null }, ...permissionItems(agent.permission)]}
              onPick={(id) => edit({ permission: id === INHERITED ? null : (id as Permission) })}
            />
          </Field>
        </>
      )}
      {!choices && (
        <Field label="Model">
          <Button icon={<UndoIcon />} disabled={refreshing} onClick={() => void onRefresh()}>{refreshing ? t("fetchingAgentSettings") : t("refresh")}</Button>
          <small>{t("sourceSource", { source: agent.model_catalog_source })}</small>
          {agent.model_catalog_error && <small className="fl-setting-error" role="status">{t("cannotRefreshError", { error: agent.model_catalog_error })}</small>}
        </Field>
      )}
      <Field label={t("arguments")} notes={argumentNotes(agent)} resetLabel={t("resetArguments")} onReset={agent.arguments.length > 0 ? () => edit({ arguments: [] }) : undefined}>
        <Chips label={t("addArgumentForAgent", { agent: agent.name })} placeholder={t("noArguments")} chips={chips} onAdd={addArguments} />
      </Field>
      <Field label={t("environment")} notes={environmentNotes(agent)} resetLabel={t("resetEnvironment")} onReset={environment.length > 0 ? () => edit({ environment: [] }) : undefined}>
        <Chips
          label={t("addEnvironmentVariableForAgent", { agent: agent.name })}
          placeholder="KEY=VALUE"
          chips={environment.map(({ name }) => ({ key: name, text: `${name}=•••`, onRemove: () => edit({ environment: environment.filter((variable) => variable.name !== name) }) }))}
          onAdd={addVariables}
        />
      </Field>
    </div>
  );
}

interface AgentRowProps {
  agent: ConfiguredAgent;
  allAgents: Permission;
  onToggle: (name: string, enabled: boolean) => void;
  onSave: SaveLaunch;
  onRefresh: (name: string) => Promise<void>;
}

export function AgentRow({ agent, allAgents, onToggle, onSave, onRefresh }: AgentRowProps) {
  const id = useId();
  const [isOpen, setOpen] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const { problem, save } = useSaving(onSave);
  return (
    <>
      <div className="fl-setting">
        <span className="fl-setting-icon">
          <AgentBrandIcon family={agent.family} />
        </span>
        <div className="fl-setting-text">
          <div className="st-agent-name">
            <b id={`${id}-name`}>{agent.name}</b>
            {agent.program_found ? <ProviderMark provider={agent.provider} /> : <small className="fl-setting-error">{agentNote(agent)}</small>}
            {agent.is_unrestricted && <small className="fl-setting-error">{permissionLabel("full_access")}</small>}
          </div>
          <code className="st-command" data-tip-overflow="">
            {agent.command_line}
          </code>
          {problem !== undefined && (
            <small className="fl-setting-error" role="alert">
              {unsaved(problem)}
            </small>
          )}
        </div>
        <div className="fl-setting-control">
          <Switch labelledBy={`${id}-name`} checked={agent.enabled} disabled={!agent.program_found && !agent.enabled} onChange={(enabled) => onToggle(agent.name, enabled)} />
          <IconButton label={`${isOpen ? t("collapse") : t("expand")} ${agent.name}`} className="st-expand" aria-expanded={isOpen} aria-controls={`${id}-fields`} onClick={() => setOpen(!isOpen)}>
            <ChevronDownIcon />
          </IconButton>
        </div>
      </div>
      <div id={`${id}-fields`} hidden={!isOpen}>
        {isOpen && <AgentFields agent={agent} allAgents={allAgents} onEdit={(edit) => save(agentChange(agent, edit))} onRefresh={async () => {
          if (refreshing) return;
          setRefreshing(true);
          await onRefresh(agent.name);
          setRefreshing(false);
        }} refreshing={refreshing} />}
      </div>
    </>
  );
}
