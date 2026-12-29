import { useState } from "react";
import type { KeyboardEvent } from "react";
import type { AgentRequest } from "../agentWorkflow";
import type { GitAction, LocalChanges, PendingOperation } from "../core";
import type { BranchPurpose } from "../gitBranches";
import { outgoingCount, pushPlace, remotePlace, sendTo } from "../gitBranches";
import { count, sessionNumber } from "../format";
import { BranchIcon, Button, CheckIcon, ChevronDownIcon, ClockIcon, CloseIcon, CloudIcon, CommitIcon, EyeOffIcon, FileIcon, FileLockIcon, IconButton, LayersIcon, MenuButton, MoreIcon, PlusIcon, PullRequestIcon, RefreshIcon, SendIcon, SkipIcon, SparkIcon, StopIcon, TrashIcon, UndoIcon } from "../kit";
import type { DiffMode } from "../kit";
import { commitBlocker, commitChoices, continueBlocker } from "../localChanges";
import type { CommitNext, CommitPlan } from "../localChanges";
import { BranchPicker, StashForm } from "./BranchPicker";
import { HistoryDialog } from "./HistoryDialog";
import { PullDialog } from "./PullDialog";
import { PullRow } from "./PullParts";
import { Question } from "./Question";
import { PathName } from "./ReviewFiles";
import type { LocalChangesState } from "./useLocalChanges";
import type { Peer } from "../sessionDiff";
import type { OwnCommit } from "./useOwnCommit";
import { usePullWatch } from "./usePullWatch";
import "./localChanges.css";
import { labels, t } from "../language";
import { Outgoing } from "./Outgoing";

const PENDING: Record<PendingOperation, string> = labels({ merge: "merging", rebase: "rebasing", cherry_pick: "cherryPicking", revert: "reverting" });

export const CONFLICT_STATES: Record<string, string> = { UU: "both modified", AA: "both added", DU: "deleted by us", UD: "deleted by them", AU: "added by us", UA: "added by them", DD: "both deleted" };
const CHOICE_ICONS = { amend: <CommitIcon />, push: <SendIcon />, sync: <RefreshIcon />, pull_request: <PullRequestIcon /> };

export const ConflictMark = ({ state = "U" }: { state?: string }) => <span className="lc-conflict" role="img" aria-label="Conflict" data-tip={CONFLICT_STATES[state] ?? "unmerged"}>{state}</span>;

export type Tool = BranchPurpose | "stash" | "history" | "pull_request";

interface Props {
  state: LocalChangesState;
  own?: OwnCommit;
  path: string;
  onCompose: (request: AgentRequest) => void;
  agents: Peer[];
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  onConflict: (path: string) => void;
  tool: Tool | undefined;
  onTool: (tool: Tool | undefined) => void;
}

export function GitHead({ state, path, onCompose, own, agents, mode, onMode, onConflict, tool, onTool }: Props) {
  const commitAll = async ({ commitAll: commit, plan }: OwnCommit) => {
    if (await commit() && plan?.next === "pull_request") onTool("pull_request");
  };
  const { data, problem, branches } = state;
  const act = (action: GitAction) => {
    onTool(undefined);
    void state.act(action);
  };
  return (
    <>
      <CommitBox state={state} own={own} tool={tool} onTool={onTool} />
      <Outgoing state={state} agents={agents} />
      {tool === "stash" && <StashForm onStash={(message) => act({ kind: "stash", message })} onClose={() => onTool(undefined)} />}
      {tool === "history" && <HistoryDialog state={state} agents={agents} mode={mode} onMode={onMode} onAct={act} onClose={() => onTool(undefined)} />}
      {tool === "pull_request" && branches?.push_target && <PullDialog state={state} path={path} onCompose={onCompose} place={remotePlace(branches.push_target.addresses[0]!)} onClose={() => onTool(undefined)} />}
      {tool && tool !== "stash" && tool !== "history" && tool !== "pull_request" && branches && <BranchPicker key={tool} branches={branches} current={data?.branch ?? null} purpose={tool} onOpened={state.reload} onPick={act} onClose={() => onTool(undefined)} />}
      <Waiting state={state} />
      {own && own.foreign.length > 0 && (
        <div className="lc-wait lc-foreign" role="alertdialog" aria-label={t("otherChangesAlreadyStaged")}>
          <span data-tip={own.foreign.join("\n")}>{t("alreadyStagedFiles", { files: own.foreign.length === 1 ? own.foreign[0]!.split("/").at(-1)! : t("countOtherFiles", { count: count(own.foreign.length) }) })}</span>
          <Button icon={<CheckIcon />} autoFocus onClick={() => void commitAll(own)}>{t("commitAllStaged")}</Button>
          <IconButton label={t("cancelLocalChanges")} onClick={own.dismiss}><CloseIcon /></IconButton>
        </div>
      )}
      {data?.pending && <PendingBar pending={data.pending} state={state} />}
      {(own?.problem ?? problem) && <p className="lc-problem" role="alert">{own?.problem ?? problem}</p>}
      {data && !data.is_settled && <p className="lc-empty" role="status">{t("filesStillChanging")}</p>}
      {own && own.left.length > 0 && <p className="lc-empty" role="status" data-tip={own.left.join("\n")}>{t("countFilesNotFullyCommitted", { count: count(own.left.length) })}</p>}
      {data && data.secrets.length > 0 && <SecretNotice key={data.secrets.map(({ path }) => path).join("\n")} secrets={data.secrets} state={state} />}
      <UndoRow state={state} />
      {data && data.conflicts.length > 0 && (
        <section aria-label="Conflict">
          <div className="lc-title"><b>Conflict</b><em>{count(data.conflicts.length)}</em></div>
          <ul>{data.conflicts.map((path) => <ConflictRow key={path} path={path} onOpen={onConflict} />)}</ul>
        </section>
      )}
    </>
  );
}

export function Waiting({ state }: { state: LocalChangesState }) {
  const { waiting } = state;
  return <>
    {state.doing && <p className="lc-empty" role="status">{state.doing}</p>}
    {waiting && (
      <div className="lc-wait" role="alertdialog" aria-label={waiting.lost > 0 ? t("deleteBranch") : t("agentIsRunning")}>
        <span>{waiting.lost > 0 ? t("countCommitsExistOnlyOnBranch", { count: count(waiting.lost), branch: "branch" in waiting.action ? waiting.action.branch : "" }) : t("agentsRunningInThisWorktree", { agents: waiting.agents.map(({ id, name }) => `${name} ${sessionNumber(id)}`).join(", ") })}</span>
        <Button variant="danger" icon={waiting.lost > 0 ? <TrashIcon /> : <CheckIcon />} autoFocus onClick={() => void state.act(waiting.action, true)}>{waiting.lost > 0 ? t("deleteAnywayLocalChanges") : t("continueAnyway")}</Button>
        <IconButton label={t("cancelLocalChanges")} onClick={state.dismiss}><CloseIcon /></IconButton>
      </div>
    )}
  </>;
}

export function UndoRow({ state }: { state: LocalChangesState }) {
  const { undoable } = state;
  if (!undoable) return null;
  return (
    <p className="lc-undo" role="status">
      {"id" in undoable ? <span data-tip={undoable.paths.join("\n")}>{t(undoable.isResolve ? "resolvedFiles" : "discardedFiles", { files: undoable.paths.length === 1 ? undoable.paths[0]!.split("/").at(-1)! : t("countFiles", { count: count(undoable.paths.length) }) })}</span> : <span data-tip-overflow="">{t("deletedTarget", { target: undoable.label })}</span>}
      <Button icon={<UndoIcon />} disabled={"id" in undoable ? state.isWriting : state.isBusy} onClick={() => void state.undo()}>{t("undo")}</Button>
    </p>
  );
}

function SecretNotice({ secrets, state }: { secrets: LocalChanges["secrets"]; state: LocalChangesState }) {
  const [isAsking, setAsking] = useState(false);
  const paths = secrets.map(({ path }) => path);
  const tracked = secrets.filter(({ is_tracked }) => is_tracked);
  const name = paths.length === 1 ? paths[0]!.split("/").at(-1) : `${count(paths.length)} secret`;
  const ignore = () => {
    setAsking(false);
    void state.ignore(paths);
  };
  return (
    <div className="lc-wait lc-secret" role="alert">
      <FileLockIcon />
      <span data-tip={paths.join("\n")}>{name}{isAsking ? "" : tracked.length > 0 ? t("isTracked") : t("notIgnored")}</span>
      {isAsking ? <Question label="git rm --cached" icon={<EyeOffIcon />} onYes={ignore} onNo={() => setAsking(false)} /> :
        <Button icon={<PlusIcon />} aria-label="Add to .gitignore" disabled={state.isWriting} data-tip={tracked.length > 0 ? t("addToGitignoreAndGitRm", { paths: tracked.map(({ path }) => path).join(" ") }) : "Add to .gitignore"} onClick={() => (tracked.length > 0 ? setAsking(true) : ignore())}>.gitignore</Button>}
    </div>
  );
}

const COMMANDS: Record<PendingOperation, string> = { merge: "merge", rebase: "rebase", cherry_pick: "cherry-pick", revert: "revert" };

export function PendingBar({ pending, state }: { pending: PendingOperation; state: LocalChangesState }) {
  const [asked, setAsked] = useState<"skip" | "abort">();
  const blocker = state.data && continueBlocker(state.data);
  const run = (kind: "skip" | "abort") => { setAsked(undefined); void state.act({ kind }); };
  return (
    <div className="lc-wait lc-pending">
      <span>{PENDING[pending]}</span>
      {asked ? <Question label={`git ${COMMANDS[pending]} --${asked}`} icon={asked === "skip" ? <SkipIcon /> : <CloseIcon />} onYes={() => run(asked)} onNo={() => setAsked(undefined)} /> : <>
        <Button variant="danger" icon={<CloseIcon />} aria-label={`Abort ${COMMANDS[pending]}`} disabled={state.isBusy} onClick={() => setAsked("abort")}>Abort</Button>
        {pending !== "merge" && <Button icon={<SkipIcon />} aria-label={`Skip ${COMMANDS[pending]}`} data-tip={`git ${COMMANDS[pending]} --skip`} disabled={state.isBusy} onClick={() => (blocker?.isEmpty ? run("skip") : setAsked("skip"))}>Skip</Button>}
        <Button icon={<CheckIcon />} disabled={state.isBusy || !!blocker} data-tip={blocker?.reason} onClick={() => void state.act({ kind: "continue" })}>Continue</Button>
      </>}
    </div>
  );
}

function ConflictRow({ path, onOpen }: { path: string; onOpen: (path: string) => void }) {
  return (
    <li className="rv-file lc-file" onClick={() => onOpen(path)}>
      <button type="button" data-tip={path}><FileIcon path={path} status="conflict" /><PathName path={path} /></button>
      <ConflictMark />
    </li>
  );
}

function CommitBox({ state, own, tool, onTool }: { state: LocalChangesState; own?: OwnCommit; tool: Tool | undefined; onTool: (tool: Tool | undefined) => void }) {
  const { data, message, branches } = state;
  const isBusy = state.isBusy || !!own?.isBusy;
  const isWriting = state.isWriting || !!own?.isBusy;
  const staged = state.entries.filter(({ side }) => side === "staged").length;
  const isStuck = !data || !!data.pending || data.conflicts.length > 0;
  const branch = data?.branch ?? "HEAD";
  const target = branches?.push_target;
  const watched = usePullWatch(state);
  const pick = (id: string) => (id === "push" ? void state.act(sendTo("push", branches)) : id === "fetch" || id === "pull" ? void state.act({ kind: id }) : onTool(id as Tool));
  const blocker = data ? commitBlocker(data, message, !!own) : t("readingHistoryDialog");
  const commit = async (plan?: CommitPlan) => {
    const isDone = await (own ? own.commit(plan) : state.commit([], plan));
    if (isDone && plan?.next === "pull_request") onTool("pull_request");
  };
  const submit = () => !blocker && !isWriting && void commit();
  const choices = data ? commitChoices(data, message, !!own, target ? pushPlace(target) : undefined) : [];
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey)) return;
    event.preventDefault();
    submit();
  };
  return (
    <form className="lc-commit" onSubmit={(event) => { event.preventDefault(); submit(); }}>
      <div className="lc-message">
        <textarea aria-label={t("commitMessage")} placeholder={state.isDrafting ? t("drafting") : t("commitMessage")} aria-busy={state.isDrafting} rows={2} value={message} onChange={(event) => state.onMessage(event.target.value)} onKeyDown={onKeyDown} />
        {state.isDrafting ? <IconButton label={t("stopDrafting")} onClick={state.stopDraft}><StopIcon /></IconButton> :
          !message && <IconButton label={state.draft ? t("draftWithTheLocalModel") : t("stageFilesToDraftAMessage")} disabled={!state.draft || isWriting} onClick={state.draft}><SparkIcon /></IconButton>}
      </div>
      {state.unread.length > 0 && <small className="lc-unread" role="status" data-tip={state.unread.join("\n")}>{t("modelDidNotFullyReadCount", { count: count(state.unread.length) })}</small>}
      <div>
        <button type="button" className="lc-branch" aria-label={t("switchBranch")} aria-expanded={tool === "switch"} disabled={isStuck || isBusy} data-tip={data?.upstream ? t("tracksUpstream", { upstream: data.upstream }) : t("noUpstream")} onClick={() => onTool(tool === "switch" ? undefined : "switch")}>
          <BranchIcon /><b>{data ? data.branch ?? data.rebasing ?? "detached HEAD" : ""}</b>
          {!!data?.ahead && <small aria-label={t("countCommitsAhead", { count: data.ahead })}>↑{count(data.ahead)}</small>}
          {!!data?.behind && <small aria-label={t("countCommitsBehind", { count: data.behind })}>↓{count(data.behind)}</small>}
          <ChevronDownIcon />
        </button>
        <MenuButton label={t("moreGitActions")} className="fl-icon-button" align="end" disabled={!data || isBusy} onPick={pick} items={[
          { id: "history", icon: <ClockIcon />, label: t("commitHistoryLocalChanges") },
          { id: "fetch", startsGroup: true, icon: <RefreshIcon />, label: target ? `Fetch ← ${remotePlace(target.fetch_address)}` : "Fetch", disabled: !target, tip: target ? undefined : t("repoHasNoRemote") },
          { id: "pull", icon: <CloudIcon />, label: "Pull", badge: data?.behind ? `↓${count(data.behind)}` : undefined, disabled: isStuck || !data?.upstream, tip: data?.upstream ?? t("noUpstream") },
          { id: "push", icon: <SendIcon />, label: target ? `Push ${data?.branch ?? "HEAD"} → ${pushPlace(target)}` : "Push", badge: branches && outgoingCount(branches) ? `↑${count(outgoingCount(branches))}` : undefined, disabled: isStuck || !target || !branches?.outgoing, tip: target ? undefined : t("repoHasNoRemote") },
          { id: "pull_request", icon: <PullRequestIcon />, label: target ? `Pull request ↔ ${remotePlace(target.addresses[0]!)}` : "Pull request", disabled: !target || !data?.branch, tip: target ? undefined : t("repoHasNoRemote") },
          { id: "merge", icon: <BranchIcon />, label: t("mergeIntoBranch", { branch }), disabled: isStuck, startsGroup: true },
          { id: "rebase", icon: <BranchIcon />, label: t("rebaseBranchOnto", { branch }), disabled: isStuck || !data?.branch },
          { id: "stash", icon: <LayersIcon />, label: "Stash…", disabled: isStuck || state.entries.length === 0, startsGroup: true },
          { id: "delete", icon: <TrashIcon />, label: t("deleteBranchLocalChanges"), isDanger: true, disabled: !branches, startsGroup: true },
        ]}><MoreIcon /></MenuButton>
      </div>
      <div className="lc-split">
        <Button type="submit" variant="primary" icon={<CheckIcon />} disabled={!!blocker || isWriting} data-tip={blocker} data-tip-key="⌘↵">{own ? t("commitPartOfName", { name: own.name }) : <>Commit{staged > 0 && t("countFilesLocalChanges", { count: count(staged) })}</>}</Button>
        <MenuButton label={t("moreCommitActions")} className="fl-button fl-button-primary" align="end" disabled={!data || isBusy} onPick={(id) => void commit(id === "amend" ? { amend: true } : { next: id as CommitNext })}
          items={choices.map(({ id, label, blocker: reason }) => ({ id, label, icon: CHOICE_ICONS[id], disabled: !!reason, tip: reason, startsGroup: id === "push" || id === "pull_request" }))}><ChevronDownIcon /></MenuButton>
      </div>
      <PullRow watched={watched} onOpen={() => onTool("pull_request")} />
    </form>
  );
}
