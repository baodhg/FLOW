import { useEffect, useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import { ProviderMark } from "./AgentParts";
import { addMcpServers, changeMcpServer, checkMcpServers, listMcpServers, moveAgentMcpServer, readMcpPaste, removeMcpServer, toFailure } from "../core";
import type { Failure } from "../core";
import { shortAge } from "../format";
import { AgentBrandIcon, AgentIcon, Button, CommandLine, FlowMark, MachineIcon, WorktreeIcon, CheckIcon, ChevronDownIcon, CloseIcon, FolderIcon, IconButton, LockIcon, PlusIcon, RefreshIcon, ServerIcon, SettingRow, ShareIcon, StatusIcon, Switch, TerminalIcon, ToPanelIcon, TrashIcon } from "../kit";
import { flowCommand, flowLevels, flowScopes, blockText, destinationText, problemText, stateIcon, stateText } from "../mcpServers";
import type { FlowAccess, AgentOwnServer, McpChange, McpCheck, McpConnection, McpList, McpPaste, McpServer } from "../mcpServers";
import { FailureNotice } from "./FailureNotice";
import { t } from "../language";

const PASTE_DELAY = 150;
const KIND_LABELS: Record<McpConnection["kind"], string> = { get command() { return t("localCommand"); }, url: "URL" };
const KIND_ICONS: Record<McpConnection["kind"], ReactNode> = { command: <TerminalIcon />, url: <ServerIcon /> };

type Run = (request: () => Promise<McpList>) => Promise<boolean>;

function useMcpList() {
  const [list, setList] = useState<McpList>();
  const [failure, setFailure] = useState<Failure>();
  const [isBusy, setBusy] = useState(false);
  const run: Run = async (request) => {
    setBusy(true);
    try {
      setList(await request());
      setFailure(undefined);
      return true;
    } catch (reason) {
      setFailure(toFailure(reason));
      return false;
    } finally {
      setBusy(false);
    }
  };
  useEffect(() => void run(listMcpServers), []);
  return { list, failure, isBusy, run };
}

function DestinationMark({ connection }: { connection: McpConnection }) {
  const text = destinationText(connection.destination);
  return (
    <span className="mc-mark" data-target={connection.destination.kind} role="img" aria-label={text} data-tip={text}>
      {connection.destination.kind === "local" ? <LockIcon /> : <ShareIcon />}
    </span>
  );
}

function StateMark({ check }: { check: McpCheck | null }) {
  const icon = stateIcon(check);
  if (!icon) return null;
  const text = stateText(check, (at) => shortAge(at, Date.now()));
  return (
    <span className="mc-state" data-state={check?.state} role="img" aria-label={text} data-tip={text}>
      {icon === "attention" ? <i className="fl-attention" /> : <StatusIcon state={icon} />}
    </span>
  );
}

function CheckButton({ check, isBusy, onCheck }: { check?: McpCheck | null; isBusy: boolean; onCheck: () => void }) {
  return (
    <Button icon={<RefreshIcon />} data-tip={check ? stateText(check, (at) => shortAge(at, Date.now())) : undefined} disabled={isBusy} onClick={onCheck}>
      {t("checkAgain")}
    </Button>
  );
}

function ServerRow({ server, onOpen }: { server: McpServer; onOpen: () => void }) {
  return (
    <li className="mc-row">
      <button type="button" className="mc-open" aria-label={t("openServer", { server: server.name })} onClick={onOpen}>
        <span className="fl-setting-icon" data-tip={KIND_LABELS[server.connection.kind]}>{KIND_ICONS[server.connection.kind]}</span>
        <span className="mc-text">
          <span className="mc-line">
            <b>{server.name}</b>
            <DestinationMark connection={server.connection} />
            <StateMark check={server.last_check} />
          </span>
          <code className="st-command">{server.connection.text}</code>
        </span>
        <span className="mc-agents" data-tip={server.agents.join(", ") || t("notEnabledForAnyAgent")}>
          <AgentIcon />
          {t("countAgents", { count: server.agents.length })}
        </span>
        <span className="mc-chevron">
          <ChevronDownIcon />
        </span>
      </button>
    </li>
  );
}

function OwnRow({ own, isBusy, onMove }: { own: AgentOwnServer; isBusy: boolean; onMove: () => void }) {
  const names = [...own.environment, ...own.headers];
  return (
    <li className="mc-row mc-own">
      <span className="fl-setting-icon">{KIND_ICONS[own.connection.kind]}</span>
      <span className="mc-text">
        <span className="mc-line">
          <b>{own.name}</b>
          <DestinationMark connection={own.connection} />
          {own.is_shared && <small>{t("duplicatesAServerInFlow")}</small>}
        </span>
        <code className="st-command">{own.connection.text}</code>
        {names.length > 0 && <Masked names={names} />}
        <span className="mc-line">
          {own.declared_in.map(({ agent, path }) => (
            <span key={path} className="mc-stays">
              <AgentBrandIcon family={agent} size={13} />
              {agent} <code>{path}</code>
            </span>
          ))}
        </span>
      </span>
      <span className="mc-move" data-tip={own.ignored.length > 0 ? t("flowCannotKeepFields", { fields: own.ignored.join(", ") }) : undefined}>
        <Button icon={<ToPanelIcon />} aria-label={t("moveServerToFlow", { server: own.name })} disabled={isBusy || own.ignored.length > 0} onClick={onMove}>
          {t("moveToFlow")}
        </Button>
      </span>
    </li>
  );
}

function usePaste(text: string) {
  const [answer, setAnswer] = useState<{ text: string; paste?: McpPaste; failure?: Failure }>();
  useEffect(() => {
    if (text.trim() === "") return;
    let isCurrent = true;
    const timer = window.setTimeout(() => {
      readMcpPaste(text).then(
        (paste) => isCurrent && setAnswer({ text, paste }),
        (reason: unknown) => isCurrent && setAnswer({ text, failure: toFailure(reason) }),
      );
    }, PASTE_DELAY);
    return () => {
      isCurrent = false;
      window.clearTimeout(timer);
    };
  }, [text]);
  return answer?.text === text ? answer : undefined;
}

function AddServers({ isBusy, onAdd, onClose }: { isBusy: boolean; onAdd: (text: string, names: string[]) => void; onClose: () => void }) {
  const [text, setText] = useState("");
  const [skipped, setSkipped] = useState<string[]>([]);
  const answer = usePaste(text);
  const { found = [], unread = [] } = answer?.paste ?? {};
  const problem = answer?.paste?.problem;
  const chosen = found.filter(({ name, is_added }) => !is_added && !skipped.includes(name));
  const toggle = (name: string) => setSkipped(skipped.includes(name) ? skipped.filter((item) => item !== name) : [...skipped, name]);
  return (
    <form
      className="mc-add"
      aria-label={t("addServer")}
      onKeyDown={(event) => event.key === "Escape" && onClose()}
      onSubmit={(event) => {
        event.preventDefault();
        if (chosen.length > 0 && !isBusy) onAdd(text, chosen.map(({ name }) => name));
      }}
    >
      <textarea
        className="mc-paste"
        aria-label={t("commandUrlOrMcpserversBlock")}
        aria-invalid={problem ? true : undefined}
        placeholder={'npx -y @scope/server\nhttps://mcp.example.com/mcp\n{ "mcpServers": { … } }'}
        rows={5}
        autoFocus
        spellCheck={false}
        autoCapitalize="off"
        autoCorrect="off"
        value={text}
        onChange={(event) => {
          setText(event.target.value);
          setSkipped([]);
        }}
      />
      {problem && (
        <p className="fl-setting-error" role="alert">
          {problemText(problem)}
        </p>
      )}
      {answer?.failure && <FailureNotice title={t("cannotReadThePastedText")} failure={answer.failure} />}
      {(found.length > 0 || unread.length > 0) && (
        <ul className="mc-found" aria-label={t("serversFound")}>
          {found.map((server, index) => {
            const secrets = [...server.environment, ...server.headers];
            return (
              <li key={index}>
                <label data-disabled={server.is_added || undefined}>
                  <input type="checkbox" checked={!server.is_added && !skipped.includes(server.name)} disabled={server.is_added} onChange={() => toggle(server.name)} />
                  <span className="mc-text">
                    <span className="mc-line">
                      <b>{server.name}</b>
                      <DestinationMark connection={server.connection} />
                      {server.is_added && <small>{t("alreadyAdded")}</small>}
                      {server.ignored.length > 0 && <small className="fl-setting-error">{t("skippedItems", { items: server.ignored.join(", ") })}</small>}
                    </span>
                    <code className="st-command">{server.connection.text}</code>
                    {secrets.length > 0 && <Masked names={secrets} />}
                  </span>
                </label>
              </li>
            );
          })}
          {unread.map(({ name, line, problem: reason }) => (
            <li key={`unread:${name ?? line}`} className="mc-unread">
              <StatusIcon state="failed" />
              <b>{name ?? t("lineLine", { line: line! })}</b>
              <small className="fl-setting-error">{problemText(reason)}</small>
            </li>
          ))}
        </ul>
      )}
      <div className="st-actions">
        <Button icon={<PlusIcon />} variant="primary" type="submit" disabled={chosen.length === 0 || isBusy}>
          {chosen.length > 0 ? t("addCountServers", { count: chosen.length }) : t("add")}
        </Button>
        <Button icon={<CloseIcon />} onClick={onClose}>
          {t("cancel")}
        </Button>
      </div>
    </form>
  );
}

function Masked({ names }: { names: string[] }) {
  return (
    <span className="mc-masked">
      {names.map((name) => (
        <code key={name}>{name}=•••</code>
      ))}
    </span>
  );
}

function Facts({ server }: { server: McpServer }) {
  const { connection, environment, headers } = server;
  return (
    <div className="mc-facts">
      <code>{connection.text}</code>
      {environment.length > 0 && <Masked names={environment} />}
      {headers.length > 0 && <Masked names={headers} />}
    </div>
  );
}

function ToggleRow({ icon, label, detail, mark, checked, disabled, onChange }: { icon: ReactNode; label: string; detail?: string; mark?: ReactNode; checked: boolean; disabled: boolean; onChange: (enabled: boolean) => void }) {
  const id = useId();
  return (
    <SettingRow icon={icon} label={label} labelId={id} detail={detail}>
      {mark}
      <Switch labelledBy={id} checked={checked} disabled={disabled} onChange={onChange} />
    </SettingRow>
  );
}

function Group({ title, note, actions, children }: { title: string; note?: string; actions?: ReactNode; children: ReactNode }) {
  const id = useId();
  return (
    <section className="mc-group" aria-labelledby={id}>
      <header>
        <h3 id={id}>{title}</h3>
        {note && <small>{note}</small>}
        {actions && <div className="st-actions">{actions}</div>}
      </header>
      {children}
    </section>
  );
}

function ServerDetail({ server, list, isBusy, run, onBack }: { server: McpServer; list: McpList; isBusy: boolean; run: Run; onBack: () => void }) {
  const [isRemoving, setRemoving] = useState(false);
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => title.current?.focus(), []);
  const change = (next: McpChange) => void run(() => changeMcpServer(server.name, next));
  const used = list.repos.filter((repo) => server.repos.includes(repo)).length;
  return (
    <div className="mc-detail">
      <header className="mc-head">
        <IconButton label={t("backToMcpList")} className="mc-back" onClick={onBack}>
          <ChevronDownIcon />
        </IconButton>
        <h3 ref={title} tabIndex={-1}>
          {server.name}
        </h3>
        <DestinationMark connection={server.connection} />
        <StateMark check={server.last_check} />
        <div className="st-actions">
          {server.last_check?.state === "needs_sign_in" && (
            <span data-tip={t("signInIsNotSupportedYet")}>
              <Button icon={<LockIcon />} variant="primary" disabled>
                {t("signIn")}
              </Button>
            </span>
          )}
          <CheckButton check={server.last_check} isBusy={isBusy} onCheck={() => void run(() => checkMcpServers([server.name]))} />
          {isRemoving ? (
            <>
              <Button icon={<TrashIcon />} variant="danger" disabled={isBusy} onClick={() => void run(() => removeMcpServer(server.name)).then((isDone) => isDone && onBack())}>
                {t("deleteServer", { server: server.name })}
              </Button>
              <Button icon={<CloseIcon />} onClick={() => setRemoving(false)}>
                {t("keep")}
              </Button>
            </>
          ) : (
            <IconButton isDanger label={t("deleteServer", { server: server.name })} onClick={() => setRemoving(true)}>
              <TrashIcon />
            </IconButton>
          )}
        </div>
      </header>
      <Facts server={server} />
      <Group title={t("agents")} note={t("appliesFromTheNextSession")}>
        {list.agents.map(({ name, provider, family }) => {
          const blocked = server.blocked_agents.find(({ agent }) => agent === name);
          return (
            <ToggleRow
              key={name}
              icon={<AgentBrandIcon family={family} />}
              label={name}
              detail={blocked ? blockText(blocked.reason) : undefined}
              mark={<ProviderMark provider={provider} />}
              checked={server.agents.includes(name)}
              disabled={isBusy || blocked !== undefined}
              onChange={(enabled) => change({ kind: "agent", agent: name, enabled })}
            />
          );
        })}
      </Group>
      <Group title={t("repos")} note={`${used}/${list.repos.length}`}>
        {list.repos.map((repo) => (
          <ToggleRow key={repo} icon={<FolderIcon />} label={repo.slice(repo.lastIndexOf("/") + 1)} detail={repo} checked={server.repos.includes(repo)} disabled={isBusy} onChange={(enabled) => change({ kind: "repo", repo, enabled })} />
        ))}
        {list.unread_repos.map(({ path, reason }) => (
          <SettingRow key={path} icon={<FolderIcon />} label={path.slice(path.lastIndexOf("/") + 1)} detail={path} error={reason} />
        ))}
        <ToggleRow icon={<PlusIcon />} label={t("reposAddedLater")} checked={server.includes_new_repos} disabled={isBusy} onChange={(enabled) => change({ kind: "new_repos", enabled })} />
      </Group>
    </div>
  );
}

function FlowRow({ list, onOpen }: { list: McpList; onOpen: () => void }) {
  const { access, worktree_repos } = list.flow_mcp;
  const hint = access.length > 1
    ? t("grantedTotalRepos", { granted: worktree_repos.length, total: access.length })
    : access[0] ? flowScopes[access[0].worktrees] : t("noRepos");
  const families = [...new Set(list.agents.map((agent) => agent.family).filter((family) => family !== null))];
  return (
    <li className="mc-row">
      <button type="button" className="mc-open" id="mc-flow" onClick={onOpen}>
        <span className="fl-setting-icon"><FlowMark /></span>
        <span className="mc-text">
          <span className="mc-line"><b>FLOW MCP</b><span className="mc-mark" data-tip={t("runsOnThisMachine")}><MachineIcon /></span><small>{t("builtIn")}</small></span>
          <span className="mc-scope"><WorktreeIcon />{t("deskWorktrees")}<span>{hint}</span></span>
        </span>
        <span className="mc-agents" data-tip={families.join(", ")}>{families.map((family) => <AgentBrandIcon key={family} family={family} />)}</span>
        <span className="mc-chevron"><ChevronDownIcon /></span>
      </button>
    </li>
  );
}

function AccessRows({ access, directory }: { access: FlowAccess; directory: string | null }) {
  const [show, setShow] = useState(false);
  const command = flowCommand(access);
  const state = { enabled: "done", confirm: "waiting", inactive: "idle", unknown: "failed" } as const;
  return (
    <>
      <SettingRow icon={<FolderIcon />} label={t("rootRepo")} detail={access.root} error={access.level === "unreadable" ? t("cannotReadTheMcpPermissionFile") : undefined}>
        <span className="mc-access" role="status"><LockIcon />{flowLevels[access.level]}</span>
      </SettingRow>
      <SettingRow icon={<WorktreeIcon />} label={t("deskWorktrees")} detail={directory ?? t("noFolderChosen")}>
        <span className="mc-access" role="status"><StatusIcon state={state[access.worktrees]} />{flowScopes[access.worktrees]}</span>
      </SettingRow>
      {command && (
        <div className="mc-cli">
          <button type="button" aria-expanded={show} onClick={() => setShow(!show)}><TerminalIcon />{t("cliCommand")}<ChevronDownIcon /></button>
          {show && <CommandLine command={command} labels={{ idle: t("copy"), copied: t("copiedMcpSettings"), failed: t("commandSelected") }} />}
        </div>
      )}
      {!command && (access.worktrees === "inactive" || access.worktrees === "confirm") && <small role="alert">{t("pathContainsControlCharacters")}</small>}
    </>
  );
}

interface FlowDetailProps {
  list: McpList;
  directory: string | null;
  onBack: () => void;
  onRefresh: () => void;
  busy: boolean;
  failure?: Failure;
}

function FlowDetail({ list, directory, onBack, onRefresh, busy, failure }: FlowDetailProps) {
  const title = useRef<HTMLHeadingElement>(null);
  const [root, setRoot] = useState<string>();
  const { access } = list.flow_mcp;
  const selected = access.find((repo) => repo.root === root) ?? access[0];
  useEffect(() => title.current?.focus(), []);
  return (
    <div className="mc-detail" onKeyDown={(event) => {
      if (event.key === "Escape" && !(event.target instanceof HTMLSelectElement)) {
        event.stopPropagation();
        onBack();
      }
    }}>
      <header className="mc-head">
        <IconButton label={t("backToMcpList")} className="mc-back" onClick={onBack}><ChevronDownIcon /></IconButton>
        <h3 ref={title} tabIndex={-1}>FLOW MCP</h3>
        <span className="mc-mark" data-tip={t("runsOnThisMachine")}><MachineIcon /></span><small>{t("builtIn")}</small>
        <div className="st-actions"><small>stdio</small><IconButton label={t("reloadPermissions")} disabled={busy} onClick={onRefresh}><RefreshIcon /></IconButton></div>
      </header>
      <Group title={t("access")} actions={!failure && access.length > 1 && (
        <select className="fl-field mc-repo" aria-label={t("rootRepo")} value={selected?.root} onChange={(event) => setRoot(event.target.value)}>
          {access.map(({ root }) => <option key={root} value={root}>{root}</option>)}
        </select>
      )}>
        {busy ? <p role="status" className="st-note">{t("readingHistoryDialog")}</p> : failure ? <FailureNotice title={t("cannotReadMcpPermissions")} failure={failure} /> : selected ? (
          <AccessRows key={selected.root} access={selected} directory={directory} />
        ) : <p className="st-note st-none">{t("noRepos")}</p>}
        {!failure && list.unread_repos.map(({ path, reason }) => <SettingRow key={path} icon={<FolderIcon />} label={path} error={reason || t("cannotReadTheRepo")} />)}
      </Group>
    </div>
  );
}

export function McpSettings({ directory }: { directory: string | null }) {
  const [builtIn, setBuiltIn] = useState(false);
  const { list, failure, isBusy, run } = useMcpList();
  const [openName, setOpenName] = useState<string>();
  const [isAdding, setAdding] = useState(false);
  const [done, setDone] = useState<{ text: string; detail?: string }>();
  const problem = failure && <FailureNotice title={list ? t("cannotChangeMcp") : t("cannotReadMcp")} failure={failure} />;
  if (!list) return <div className="mc-page">{problem ?? <p className="st-note">{t("readingHistoryDialog")}</p>}</div>;
  if (builtIn) {
    const back = () => {
      setBuiltIn(false);
      requestAnimationFrame(() => document.getElementById("mc-flow")?.focus());
    };
    return (
      <div className="mc-page">
        <FlowDetail failure={failure} list={list} directory={directory} onBack={back} onRefresh={() => void run(listMcpServers)} busy={isBusy} />
      </div>
    );
  }
  const openFlow = () => {
    setBuiltIn(true);
    if (!isBusy) void run(listMcpServers);
  };
  const opened = list.servers.find(({ name }) => name === openName);
  if (opened) {
    return (
      <div className="mc-page">
        {problem}
        <ServerDetail key={opened.name} server={opened} list={list} isBusy={isBusy} run={run} onBack={() => setOpenName(undefined)} />
      </div>
    );
  }
  const open = (name: string) => {
    setDone(undefined);
    setAdding(false);
    setOpenName(name);
  };
  const move = async (own: AgentOwnServer) => {
    let moved: { text: string; detail: string } | undefined;
    const isDone = await run(async () => {
      const { name, backups, list: next } = await moveAgentMcpServer(own.name, own.declared_in[0]!.agent);
      moved = { text: name === own.name ? t("movedServerToFlow", { server: name }) : t("movedServerToFlowNamedName", { server: own.name, name }), detail: t("backupsPaths", { paths: backups.join("\n") }) };
      return next;
    });
    if (isDone) setDone(moved);
  };
  return (
    <div className="mc-page">
      {problem}
      <Group
        title={t("servers")}
        note={String(list.servers.length + 1)}
        actions={
          <>
            {list.servers.length > 0 && <CheckButton isBusy={isBusy} onCheck={() => void run(() => checkMcpServers([]))} />}
            {!isAdding && (
              <Button icon={<PlusIcon />} variant="primary" onClick={() => setAdding(true)}>
                {t("addServer")}
              </Button>
            )}
          </>
        }
      >
        {isAdding && (
          <AddServers
            isBusy={isBusy}
            onClose={() => setAdding(false)}
            onAdd={(text, names) =>
              void run(() => addMcpServers(text, names)).then((isDone) => {
                if (!isDone) return;
                setAdding(false);
                setDone({ text: t("addedServers", { servers: names.join(", ") }) });
              })
            }
          />
        )}
        <p className="mc-done" role="status" data-tip={done?.detail}>
          {done && (
            <>
              <CheckIcon />
              {done.text}
            </>
          )}
        </p>
        <ul className="mc-list" aria-label={t("sharedServers")}>
          <FlowRow list={list} onOpen={openFlow} />
          {list.servers.map((server) => (
            <ServerRow key={server.name} server={server} onOpen={() => open(server.name)} />
          ))}
          {list.broken.map(({ name, reason }, index) => (
            <li key={`broken:${index}`} className="mc-row mc-unread">
              <StatusIcon state="failed" />
              <b>{name ?? t("itemPosition", { position: index + 1 })}</b>
              <small>{t("unreadable")}</small>
              <code className="mc-reason">{reason}</code>
            </li>
          ))}
        </ul>
      </Group>
      <Group
        title={t("inYourAgents")}
        note={String(list.agent_own.length)}
        actions={
          list.agent_own_in_projects > 0 && (
            <small data-tip={t("declaredPerProjectInClaudeJson")} tabIndex={0}>
              {t("countPerProject", { count: list.agent_own_in_projects })}
            </small>
          )
        }
      >
        {list.agent_own.length + list.agent_own_unread.length + list.agent_own_in_projects === 0 && <p className="st-note st-none">{t("noServersOfItsOwn")}</p>}
        <ul className="mc-list" aria-label={t("serversInTheAgentsOwnConfiguration")}>
          {list.agent_own.map((own) => (
            <OwnRow key={`${own.name}:${own.declared_in[0]!.agent}`} own={own} isBusy={isBusy} onMove={() => void move(own)} />
          ))}
          {list.agent_own_unread.map(({ path, name, problem: reason, detail }) => (
            <li key={`${path}:${name}`} className="mc-row mc-unread">
              <StatusIcon state="failed" />
              <b>{name ?? path}</b>
              <small>{problemText(reason)}</small>
              {detail && <code className="mc-reason">{detail}</code>}
              {name && <code className="mc-reason">{path}</code>}
            </li>
          ))}
        </ul>
      </Group>
    </div>
  );
}
