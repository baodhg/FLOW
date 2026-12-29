import { useState } from "react";
import type { ReactNode } from "react";
import { readDiff } from "../core";
import type { BranchStatus } from "../core";
import { isRowSeen, shareDiffReads } from "../sessionDiff";
import type { DiffSource } from "../sessionDiff";
import { BranchIcon, IconButton, MenuButton, PlusIcon, RefreshIcon, SegmentedControl } from "../kit";
import { GitButton } from "./GitDialog";
import type { GitGoal, GitView } from "./GitDialog";
import { GitHead } from "./GitHead";
import type { Tool } from "./GitHead";
import { revisionOf, useSessionFiles } from "./SessionFiles";
import type { TreeRead } from "./SessionFiles";
import { useLocalChanges } from "./useLocalChanges";
import { rereadPull } from "./usePullWatch";
import { useOwnCommit } from "./useOwnCommit";
import { t } from "../language";
import { sessionNumber } from "../format";

interface Props {
  branches: BranchStatus[];
  active: DiffSource;
  others: DiffSource[];
  included: number[];
  toggle: (id: number) => void;
  onSession: (id: number) => void;
  onGit: (goal: GitGoal) => void;
  view: GitView;
  children: ReactNode;
}

export function SessionChanges({ branches, active, others, included, toggle, onSession, onGit, view, children }: Props) {
  const [mode, setMode] = useState<"session" | "tree">("session");
  const [readGit] = useState(() => shareDiffReads((tree) => readDiff(tree, "since_start")));
  const [refresh, setRefresh] = useState(0);
  const sources = [active, ...others.filter((source) => included.includes(source.id))];
  const reload = () => {
    setRefresh((value) => value + 1);
    rereadPull(active.worktree);
  };
  const actions = <>
    <MenuButton label={t("viewWithAnotherSession")} className="fl-icon-button" align="end" disabled={!others.length}
      items={others.map((source) => ({ id: String(source.id), icon: <BranchIcon />, label: source.branch, badge: `${source.name} ${sessionNumber(source.id)}`, tip: source.path, disabled: sources.length >= 4 && !included.includes(source.id), checked: included.includes(source.id) }))}
      onPick={(id) => toggle(Number(id))}>
      <PlusIcon />
    </MenuButton>
    <IconButton label={t("reloadSessionChanges")} onClick={reload}><RefreshIcon /></IconButton>
  </>;
  return <section className="ws-session-changes" aria-label={t("sessionChanges")}>
    <SegmentedControl label={t("changeScope")} value={mode} onChange={setMode}
      options={[{ value: "session", label: t("bySession") }, { value: "tree", label: t("wholeWorktree") }]} />
    <GitButton onOpen={() => onGit({ worktree: active.worktree, scope: mode === "session" ? active.id : undefined })} />
    {mode === "tree" ? children : <div className="fl-card ws-session-diffs">
      <div className="ws-session-scroll">
        {sources.map((source) => <SessionSection view={view} onSession={onSession} onGit={onGit} readGit={readGit} branch={branches.find((item) => item.worktree === source.path)} key={JSON.stringify([source.id, source.path, source.worktree])} source={source} refresh={refresh} actions={source === active && actions} />)}
      </div>
    </div>}
  </section>;
}

function SessionSection({ source, refresh, branch, readGit, actions, onSession, onGit, view }: { view: GitView; actions: ReactNode; onSession: (id: number) => void; onGit: (goal: GitGoal) => void; readGit: TreeRead; source: DiffSource; refresh: number; branch?: BranchStatus }) {
  const { id, name, path, worktree } = source;
  const [tool, setTool] = useState<Tool>();
  const local = useLocalChanges(worktree, path, revisionOf(source, branch, refresh), undefined, view.modelServer);
  const files = useSessionFiles({ source, refresh, branch, readGit, local, places: view, onSession, onNewAgent: view.onNewAgent, isSeen: (key, row) => isRowSeen(view.seen, source, key, row), onOpen: (key) => onGit({ worktree, scope: id, key }) });
  const own = useOwnCommit(local, source, files.guessed);
  return <section className="ws-session-source" aria-label={`${name} ${sessionNumber(id)}`}>
    <header><strong>{name} {sessionNumber(id)}</strong><span data-tip={path}>{path.slice(path.lastIndexOf("/") + 1)}</span>{actions}</header>
    {actions && <div className="lc-root"><GitHead state={local} path={path} onCompose={(request) => view.onCompose({ ...request, recipient: id })} agents={view.agents} own={own} mode={view.mode} onMode={view.onMode} tool={tool} onTool={setTool} onConflict={(key) => onGit({ worktree, scope: "conflicts", key })} /></div>}
    {files.view}
  </section>;
}
