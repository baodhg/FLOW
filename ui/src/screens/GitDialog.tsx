import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { readDiff } from "../core";
import type { BranchStatus } from "../core";
import type { AgentRequest } from "../agentWorkflow";
import { worktreeRevision } from "../agentWorkflow";
import { count } from "../format";
import { remotePlace } from "../gitBranches";
import { AgentBrandIcon, BranchIcon, Button, ClockIcon, CloudIcon, CommitIcon, IconButton, SegmentedControl, SendIcon } from "../kit";
import type { DiffMode } from "../kit";
import { isRowSeen, seenKey, seenMark, shareDiffReads } from "../sessionDiff";
import type { DiffSource } from "../sessionDiff";
import { ChangeDiff } from "./ChangeDiff";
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

export interface GitGoal {
  worktree: string;
  scope?: number;
  key?: string;
}

export interface ChangeView extends FilePlaces {
  modelServer: string;
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
}

export interface GitView extends ChangeView {
  notes: ReviewSession;
  onCompose: (request: AgentRequest) => void;
  seen: Record<string, string | undefined>;
  onSeen: (key: string, mark: string | undefined) => void;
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

export const GitButton = ({ onOpen }: { onOpen: () => void }) => <IconButton label="Mở hộp Git" shortcut="⌃⇧G" className="git-open" aria-haspopup="dialog" onClick={onOpen}><CommitIcon /></IconButton>;

export function GitDialog({ goal, onGoal, path, sources, status, view, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [tool, setTool] = useState<Tool>();
  const state = useLocalChanges(goal.worktree, path, worktreeRevision(status), undefined, view.modelServer);
  const source = sources.find(({ id }) => id === goal.scope);
  const setScope = (scope: number | undefined) => onGoal({ worktree: goal.worktree, scope });
  const open = (key: string) => onGoal({ ...goal, key });
  useLayoutEffect(() => {
    const element = dialog.current!;
    element.showModal();
    return () => element.close();
  }, []);
  const bar = <GitBar scope={source?.id} sources={sources} state={state} onScope={setScope} onHistory={() => setTool("history")} />;
  const shared = { state, view, bar, tool, onTool: setTool, opened: goal.key, onOpen: open, onClose };
  return (
    <dialog ref={dialog} className="sd-dialog" aria-label="Git" onCancel={(event) => { event.preventDefault(); onClose(); }} onClick={(event) => event.target === event.currentTarget && onClose()}>
      {source ? <SessionScope key={source.id} {...shared} source={source} status={status} onSession={setScope} /> : <TreeScope key={TREE} {...shared} />}
    </dialog>
  );
}

function GitBar({ scope, sources, state, onScope, onHistory }: { scope: number | undefined; sources: DiffSource[]; state: LocalChangesState; onScope: (scope: number | undefined) => void; onHistory: () => void }) {
  const { data, branches } = state;
  const target = branches?.push_target;
  const isStuck = !data?.branch || !!data.pending || state.isBusy;
  const familyOf = (source: DiffSource) => source.peers.find(({ id }) => id === source.id)?.family;
  return <>
    <SegmentedControl label="Phạm vi" value={scope === undefined ? TREE : String(scope)} onChange={(value) => onScope(value === TREE ? undefined : Number(value))} options={[
      ...sources.map((source) => ({ value: String(source.id), label: sources.length > 3 ? `#${source.id}` : `${source.name} #${source.id}`, icon: <AgentBrandIcon family={familyOf(source)} size={15} /> })),
      { value: TREE, label: "Cả cây" },
    ]} />
    <span className="sd-branch" data-tip={data?.upstream ?? "Chưa có upstream"}><BranchIcon /><b>{data ? data.branch ?? "detached HEAD" : ""}</b></span>
    {!!data?.behind && <Button icon={<CloudIcon />} disabled={isStuck} data-tip={`← ${data.upstream}`} onClick={() => void state.act({ kind: "pull" })}>Pull ↓{count(data.behind)}</Button>}
    {!!data?.ahead && target && <Button icon={<SendIcon />} disabled={isStuck} data-tip={`→ ${remotePlace(target.address)}`} onClick={() => void state.act({ kind: "push" })}>Push ↑{count(data.ahead)}</Button>}
    <IconButton label="Lịch sử commit" aria-haspopup="dialog" onClick={onHistory}><ClockIcon /></IconButton>
  </>;
}

interface ScopeProps {
  state: LocalChangesState;
  view: GitView;
  bar: ReactNode;
  tool: Tool | undefined;
  onTool: (tool: Tool | undefined) => void;
  opened: string | undefined;
  onOpen: (key: string) => void;
  onClose: () => void;
}

function useFirst(opened: string | undefined, first: string | undefined, onOpen: (key: string) => void) {
  useEffect(() => {
    if (opened === undefined && first !== undefined) onOpen(first);
  }, [opened, first]);
}

function TreeScope({ state, view, bar, tool, onTool, opened, onOpen, onClose }: ScopeProps) {
  const { mode, onMode, onOpenFile, onOpenHead, onShowInFiles, onCopyPath } = view;
  useFirst(opened, (state.entries.find(({ file }) => file) ?? state.entries[0])?.key, onOpen);
  const openFile = (path: string) => {
    onClose();
    onOpenFile(state.worktree, path);
  };
  return <ChangeDiff {...{ state, bar, mode, onMode, onOpenFile, onOpenHead, onShowInFiles, onCopyPath, opened, onOpen, onClose }}>
    <GitHead state={state} mode={mode} onMode={onMode} onOpenFile={openFile} tool={tool} onTool={onTool} />
  </ChangeDiff>;
}

function SessionScope({ source, status, state, view, bar, tool, onTool, opened, onOpen, onClose, onSession }: ScopeProps & { source: DiffSource; status?: BranchStatus; onSession: (id: number) => void }) {
  const [readGit] = useState(() => shareDiffReads((tree) => readDiff(tree, "since_start")));
  const isSeen = (key: string, row: Parameters<typeof seenMark>[0]) => isRowSeen(view.seen, source, key, row);
  const files = useSessionFiles({ source, branch: status, readGit, local: state, places: view, isSeen, opened, onOpen, onSession, onLeave: onClose });
  const own = useOwnCommit(state, source, files.guessed);
  useFirst(opened, files.isReady ? (files.entries.find(({ row }) => row.verified?.added.length || row.verified?.removed.length) ?? files.entries[0])?.key : undefined, onOpen);
  const openFile = (path: string) => {
    onClose();
    view.onOpenFile(source.worktree, path);
  };
  return <SessionDiff bar={bar} isReady={files.isReady} source={source} entries={files.entries} opened={opened} onOpen={onOpen} onClose={onClose} loadGit={files.loadGit} toolsOf={(row, place) => files.rowTools(row, place, "head")}
    isSeen={isSeen} onSeen={(key, row) => view.onSeen(seenKey(source, key), isSeen(key, row) ? undefined : seenMark(row))}
    mode={view.mode} onMode={view.onMode} notes={view.notes} onCompose={view.onCompose} onOpenFile={view.onOpenFile}>
    <div className="lc-root"><GitHead state={state} own={own} mode={view.mode} onMode={view.onMode} onOpenFile={openFile} tool={tool} onTool={onTool} /></div>
    {files.view}
  </SessionDiff>;
}
