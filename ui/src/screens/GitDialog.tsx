import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { readDiff } from "../core";
import type { BranchStatus } from "../core";
import type { AgentRequest } from "../agentWorkflow";
import { worktreeRevision } from "../agentWorkflow";
import { count, sessionNumber } from "../format";
import { outgoingCount, pushPlace, sendTo } from "../gitBranches";
import { AgentBrandIcon, BranchIcon, Button, ClockIcon, CloudIcon, CommitIcon, IconButton, SegmentedControl, SendIcon } from "../kit";
import type { DiffMode } from "../kit";
import { isRowSeen, seenKey, seenMark, shareDiffReads } from "../sessionDiff";
import type { DiffSource, Peer } from "../sessionDiff";
import { ChangeDiff } from "./ChangeDiff";
import { ConflictView } from "./ConflictView";
import { GitHead } from "./GitHead";
import type { Tool } from "./GitHead";
import { SessionDiff } from "./SessionDiff";
import { useSessionFiles } from "./SessionFiles";
import type { FilePlaces } from "./useFileMenu";
import { useLocalChanges } from "./useLocalChanges";
import type { LocalChangesState } from "./useLocalChanges";
import { useOwnCommit } from "./useOwnCommit";
import type { ReviewSession } from "./useReviewNotes";
import "./gitDialog.css";
import { t } from "../language";

export interface GitGoal {
  worktree: string;
  scope?: number | "conflicts";
  key?: string;
}

export interface ChangeView extends FilePlaces {
  modelServer: string;
  agents: Peer[];
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  onCompose: (request: AgentRequest) => void;
}

export interface GitView extends ChangeView {
  notes: ReviewSession;
  seen: Record<string, string | undefined>;
  onSeen: (key: string, mark: string | undefined) => void;
  onNewAgent: (worktree: string) => void;
}

interface Props {
  goal: GitGoal;
  onGoal: (goal: GitGoal) => void;
  path: string;
  sources: DiffSource[];
  status?: BranchStatus;
  view: GitView;
  onClose: () => void;
}

const TREE = "tree";
const CONFLICTS = "conflicts";

export const GitButton = ({ onOpen }: { onOpen: () => void }) => <IconButton label={t("openGitDialog")} shortcut="⌃⇧G" className="git-open" aria-haspopup="dialog" onClick={onOpen}><CommitIcon /></IconButton>;

export function GitDialog({ goal, onGoal, path, sources, status, view, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [tool, setTool] = useState<Tool>();
  const state = useLocalChanges(goal.worktree, path, worktreeRevision(status), undefined, view.modelServer);
  const source = sources.find(({ id }) => id === goal.scope);
  const { data } = state;
  const hasConflicts = !!data && (data.conflicts.length > 0 || data.pending !== null);
  const [isChosen, setChosen] = useState(false);
  const [known, setKnown] = useState<boolean>();
  const [isNewConflict, setNewConflict] = useState(false);
  if (data && known !== hasConflicts) {
    setKnown(hasConflicts);
    setNewConflict(known === false && hasConflicts);
  }
  const isConflict = data ? hasConflicts && (goal.scope === CONFLICTS || isNewConflict || (goal.key === undefined && !isChosen)) : goal.scope === CONFLICTS;
  const setScope = (scope: GitGoal["scope"]) => {
    setChosen(true);
    setNewConflict(false);
    onGoal({ worktree: goal.worktree, scope });
  };
  const openConflict = (key: string) => onGoal({ worktree: goal.worktree, scope: CONFLICTS, key });
  const open = (key: string) => onGoal({ ...goal, key });
  useLayoutEffect(() => {
    const element = dialog.current!;
    element.showModal();
    return () => element.close();
  }, []);
  const bar = <GitBar scope={isConflict ? CONFLICTS : source?.id} conflicts={hasConflicts ? data.conflicts.length : undefined} sources={sources} state={state} onScope={setScope} onHistory={() => setTool("history")} />;
  const shared = { path, state, view, bar, tool, onTool: setTool, opened: goal.key, onOpen: open, onConflict: openConflict, onClose };
  return (
    <dialog ref={dialog} className="sd-dialog" aria-label="Git" onCancel={(event) => { event.preventDefault(); onClose(); }} onClick={(event) => event.target === event.currentTarget && onClose()}>
      {isConflict ? <ConflictView state={state} bar={bar} opened={goal.key} onOpen={openConflict} agents={view.agents} path={path} mode={view.mode} onCompose={view.onCompose} onOpenFile={(file) => { onClose(); view.onOpenFile(goal.worktree, file); }} onClose={onClose} /> : source ? <SessionScope key={source.id} {...shared} source={source} status={status} onSession={setScope} /> : <TreeScope key={TREE} {...shared} />}
    </dialog>
  );
}

function GitBar({ scope, conflicts, sources, state, onScope, onHistory }: { scope: GitGoal["scope"]; conflicts: number | undefined; sources: DiffSource[]; state: LocalChangesState; onScope: (scope: GitGoal["scope"]) => void; onHistory: () => void }) {
  const { data, branches } = state;
  const target = branches?.push_target;
  const outgoing = branches ? outgoingCount(branches) : 0;
  const isStuck = !data?.branch || !!data.pending || state.isBusy;
  const familyOf = (source: DiffSource) => source.peers.find(({ id }) => id === source.id)?.family;
  return <>
    <SegmentedControl label={t("scope")} value={scope === undefined ? TREE : String(scope)} onChange={(value) => onScope(value === TREE ? undefined : value === CONFLICTS ? CONFLICTS : Number(value))} options={[
      ...(conflicts === undefined ? [] : [{ value: CONFLICTS, label: conflicts ? `Conflict ${count(conflicts)}` : "Conflict" }]),
      ...sources.map((source) => ({ value: String(source.id), label: sources.length > 3 ? sessionNumber(source.id) : `${source.name} ${sessionNumber(source.id)}`, icon: <AgentBrandIcon family={familyOf(source)} size={15} /> })),
      { value: TREE, label: t("wholeWorktree") },
    ]} />
    {scope !== CONFLICTS && <>
    <span className="sd-branch" data-tip={data?.upstream ?? t("noUpstream")}><BranchIcon /><b>{data ? data.branch ?? data.rebasing ?? "detached HEAD" : ""}</b></span>
    {!!data?.behind && <Button icon={<CloudIcon />} disabled={isStuck} data-tip={`← ${data.upstream}`} onClick={() => void state.act({ kind: "pull" })}>Pull ↓{count(data.behind)}</Button>}
    {outgoing > 0 && target && <Button icon={<SendIcon />} disabled={isStuck} data-tip={`${branches.outgoing?.branch} → ${pushPlace(target)}`} onClick={() => void state.act(sendTo("push", branches))}>Push ↑{count(outgoing)}</Button>}
    <IconButton label={t("commitHistory")} aria-haspopup="dialog" onClick={onHistory}><ClockIcon /></IconButton>
    </>}
  </>;
}

interface ScopeProps {
  path: string;
  state: LocalChangesState;
  view: GitView;
  bar: ReactNode;
  tool: Tool | undefined;
  onTool: (tool: Tool | undefined) => void;
  opened: string | undefined;
  onOpen: (key: string) => void;
  onConflict: (path: string) => void;
  onClose: () => void;
}

function useFirst(opened: string | undefined, first: string | undefined, onOpen: (key: string) => void) {
  useEffect(() => {
    if (opened === undefined && first !== undefined) onOpen(first);
  }, [opened, first]);
}

function TreeScope({ path, state, view, bar, tool, onTool, opened, onOpen, onConflict, onClose }: ScopeProps) {
  const { mode, onMode, agents, onOpenFile, onOpenHead, onShowInFiles, onCopyPath } = view;
  useFirst(opened, (state.entries.find(({ file }) => file) ?? state.entries[0])?.key, onOpen);
  return <ChangeDiff {...{ state, bar, mode, onMode, onOpenFile, onOpenHead, onShowInFiles, onCopyPath, opened, onOpen, onClose }}>
    <GitHead state={state} path={path} onCompose={view.onCompose} agents={agents} mode={mode} onMode={onMode} onConflict={onConflict} tool={tool} onTool={onTool} />
  </ChangeDiff>;
}

function SessionScope({ source, status, state, view, bar, tool, onTool, opened, onOpen, onConflict, onClose, onSession }: ScopeProps & { source: DiffSource; status?: BranchStatus; onSession: (id: number) => void }) {
  const [readGit] = useState(() => shareDiffReads((tree) => readDiff(tree, "since_start")));
  const isSeen = (key: string, row: Parameters<typeof seenMark>[0]) => isRowSeen(view.seen, source, key, row);
  const files = useSessionFiles({ source, branch: status, readGit, local: state, places: view, isSeen, opened, onOpen, onSession, onNewAgent: view.onNewAgent, onLeave: onClose });
  const own = useOwnCommit(state, source, files.guessed);
  useFirst(opened, files.isReady && state.data ? (files.entries.find(({ row }) => row.verified?.added.length || row.verified?.removed.length) ?? files.entries[0])?.key : undefined, onOpen);
  return <SessionDiff bar={bar} isReady={files.isReady} source={source} entries={files.entries} opened={opened} onOpen={onOpen} onClose={onClose} loadGit={files.loadGit} toolsOf={(row, place) => files.rowTools(row, place, "head")}
    isSeen={isSeen} onSeen={(key, row) => view.onSeen(seenKey(source, key), isSeen(key, row) ? undefined : seenMark(row))}
    mode={view.mode} onMode={view.onMode} notes={view.notes} onCompose={view.onCompose} onOpenFile={view.onOpenFile}>
    <div className="lc-root"><GitHead state={state} path={source.path} onCompose={(request) => view.onCompose({ ...request, recipient: source.id })} agents={view.agents} own={own} mode={view.mode} onMode={view.onMode} onConflict={onConflict} tool={tool} onTool={onTool} /></div>
    {files.view}
  </SessionDiff>;
}
