import { useState } from "react";
import type { KeyboardEvent } from "react";
import type { GitAction, LocalChanges, PendingOperation } from "../core";
import type { BranchPurpose } from "../gitBranches";
import { remotePlace } from "../gitBranches";
import { count } from "../format";
import { BranchIcon, Button, CheckIcon, ChevronDownIcon, ClockIcon, CloseIcon, CloudIcon, CommitIcon, EyeOffIcon, FileIcon, FileLockIcon, IconButton, LayersIcon, MenuButton, MoreIcon, PlusIcon, PullRequestIcon, RefreshIcon, SendIcon, SparkIcon, StopIcon, TrashIcon, UndoIcon } from "../kit";
import type { DiffMode } from "../kit";
import { commitBlocker, commitChoices } from "../localChanges";
import type { CommitNext, CommitPlan } from "../localChanges";
import { BranchPicker, StashForm } from "./BranchPicker";
import { HistoryDialog } from "./HistoryDialog";
import { PullDialog } from "./PullDialog";
import { PullRow } from "./PullParts";
import { Question } from "./Question";
import { PathName } from "./ReviewFiles";
import type { LocalChangesState } from "./useLocalChanges";
import type { OwnCommit } from "./useOwnCommit";
import { usePullWatch } from "./usePullWatch";
import "./localChanges.css";

const PENDING: Record<PendingOperation, string> = { merge: "Đang merge", rebase: "Đang rebase", cherry_pick: "Đang cherry-pick", revert: "Đang revert" };

const CHOICE_ICONS = { amend: <CommitIcon />, push: <SendIcon />, sync: <RefreshIcon />, pull_request: <PullRequestIcon /> };

export type Tool = BranchPurpose | "stash" | "history" | "pull_request";

interface Props {
  state: LocalChangesState;
  own?: OwnCommit;
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  onOpenFile: (path: string) => void;
  tool: Tool | undefined;
  onTool: (tool: Tool | undefined) => void;
}

export function GitHead({ state, own, mode, onMode, onOpenFile, tool, onTool }: Props) {
  const commitAll = async ({ commitAll: commit, plan }: OwnCommit) => {
    if (await commit() && plan?.next === "pull_request") onTool("pull_request");
  };
  const { data, problem, branches, waiting } = state;
  const act = (action: GitAction) => {
    onTool(undefined);
    void state.act(action);
  };
  return (
    <>
      <CommitBox state={state} own={own} tool={tool} onTool={onTool} />
      {tool === "stash" && <StashForm onStash={(message) => act({ kind: "stash", message })} onClose={() => onTool(undefined)} />}
      {tool === "history" && <HistoryDialog state={state} mode={mode} onMode={onMode} onAct={act} onClose={() => onTool(undefined)} />}
      {tool === "pull_request" && branches?.push_target && <PullDialog state={state} place={remotePlace(branches.push_target.address)} onClose={() => onTool(undefined)} />}
      {tool && tool !== "stash" && tool !== "history" && tool !== "pull_request" && branches && <BranchPicker key={tool} branches={branches} current={data?.branch ?? null} purpose={tool} onPick={act} onClose={() => onTool(undefined)} />}
      {state.doing && <p className="lc-empty" role="status">{state.doing}</p>}
      {waiting && (
        <div className="lc-wait" role="alertdialog" aria-label={waiting.lost > 0 ? "Xoá nhánh" : "Agent đang chạy"}>
          <span>{waiting.lost > 0 ? `${count(waiting.lost)} commit chỉ có ở ${"branch" in waiting.action ? waiting.action.branch : ""}` : `${waiting.agents.map(({ id, name }) => `${name} #${id}`).join(", ")} đang chạy trong cây này`}</span>
          <Button variant="danger" icon={waiting.lost > 0 ? <TrashIcon /> : <CheckIcon />} autoFocus onClick={() => void state.act(waiting.action, true)}>{waiting.lost > 0 ? "Vẫn xoá" : "Vẫn làm"}</Button>
          <IconButton label="Thôi" onClick={state.dismiss}><CloseIcon /></IconButton>
        </div>
      )}
      {own && own.foreign.length > 0 && (
        <div className="lc-wait lc-foreign" role="alertdialog" aria-label="Đã stage sẵn phần khác">
          <span data-tip={own.foreign.join("\n")}>Đã stage sẵn {own.foreign.length === 1 ? own.foreign[0]!.split("/").at(-1) : `${count(own.foreign.length)} tệp khác`}</span>
          <Button icon={<CheckIcon />} autoFocus onClick={() => void commitAll(own)}>Commit cả</Button>
          <IconButton label="Thôi" onClick={own.dismiss}><CloseIcon /></IconButton>
        </div>
      )}
      {data?.pending && <PendingBar pending={data.pending} state={state} />}
      {(own?.problem ?? problem) && <p className="lc-problem" role="alert">{own?.problem ?? problem}</p>}
      {own && own.left.length > 0 && <p className="lc-empty" role="status" data-tip={own.left.join("\n")}>Chưa commit hết {count(own.left.length)} tệp</p>}
      {data && data.secrets.length > 0 && <SecretNotice key={data.secrets.map(({ path }) => path).join("\n")} secrets={data.secrets} state={state} />}
      <UndoRow state={state} />
      {data && data.conflicts.length > 0 && (
        <section aria-label="Xung đột">
          <div className="lc-title"><b>Xung đột</b><em>{count(data.conflicts.length)}</em></div>
          <ul>{data.conflicts.map((path) => <ConflictRow key={path} path={path} state={state} onOpenFile={onOpenFile} />)}</ul>
        </section>
      )}
    </>
  );
}

function UndoRow({ state }: { state: LocalChangesState }) {
  const { undoable } = state;
  if (!undoable) return null;
  return (
    <p className="lc-undo" role="status">
      {"id" in undoable ? <span data-tip={undoable.paths.join("\n")}>Đã bỏ {undoable.paths.length === 1 ? undoable.paths[0]!.split("/").at(-1) : `${count(undoable.paths.length)} tệp`}</span> : <span data-tip-overflow="">Đã xoá {undoable.label}</span>}
      <Button icon={<UndoIcon />} disabled={state.isBusy} onClick={() => void state.undo()}>Hoàn tác</Button>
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
      <span data-tip={paths.join("\n")}>{name}{isAsking ? "" : tracked.length > 0 ? " đang được track" : " chưa ignore"}</span>
      {isAsking ? <Question label="git rm --cached" icon={<EyeOffIcon />} onYes={ignore} onNo={() => setAsking(false)} /> :
        <Button icon={<PlusIcon />} aria-label="Add to .gitignore" disabled={state.isBusy} data-tip={tracked.length > 0 ? `Add to .gitignore và git rm --cached ${tracked.map(({ path }) => path).join(" ")}\nTệp trên đĩa giữ nguyên` : "Add to .gitignore"} onClick={() => (tracked.length > 0 ? setAsking(true) : ignore())}>.gitignore</Button>}
    </div>
  );
}

const COMMANDS: Record<PendingOperation, string> = { merge: "merge", rebase: "rebase", cherry_pick: "cherry-pick", revert: "revert" };

function PendingBar({ pending, state }: { pending: PendingOperation; state: LocalChangesState }) {
  const [isAsking, setAsking] = useState(false);
  const isBlocked = state.isBusy || !!state.data?.conflicts.length;
  return (
    <div className="lc-wait">
      <span>{PENDING[pending]}</span>
      {isAsking ? <Question label="Abort" onYes={() => { setAsking(false); void state.act({ kind: "abort" }); }} onNo={() => setAsking(false)} /> : <>
        <IconButton isDanger label={`Abort ${COMMANDS[pending]}`} disabled={state.isBusy} onClick={() => setAsking(true)}><UndoIcon /></IconButton>
        <Button icon={<CheckIcon />} disabled={isBlocked} data-tip={state.data?.conflicts.length ? "Còn tệp xung đột" : undefined} onClick={() => void state.act({ kind: "continue" })}>Continue</Button>
      </>}
    </div>
  );
}

function ConflictRow({ path, state, onOpenFile }: { path: string; state: LocalChangesState; onOpenFile: (path: string) => void }) {
  const [side, setSide] = useState<"current" | "incoming">();
  const pick = (id: string) => (id === "resolved" ? void state.stage([{ path, old_path: null, lines: null }]) : setSide(id as "current" | "incoming"));
  return (
    <li className="rv-file lc-file" onClick={() => onOpenFile(path)}>
      <button type="button" data-tip={path}><FileIcon /><PathName path={path} /></button>
      <span onClick={(event) => event.stopPropagation()}>
        {side ? <Question label={side === "current" ? "Lấy current" : "Lấy incoming"} onYes={() => { setSide(undefined); void state.act({ kind: "resolve", path, side }); }} onNo={() => setSide(undefined)} /> :
          <MenuButton label={`Resolve ${path}`} className="fl-icon-button" align="end" disabled={state.isBusy} onPick={pick} items={[
            { id: "resolved", icon: <CheckIcon />, label: "Đánh dấu đã resolve" },
            { id: "current", icon: <BranchIcon />, label: "Lấy current", startsGroup: true },
            { id: "incoming", icon: <BranchIcon />, label: "Lấy incoming" },
          ]}><MoreIcon /></MenuButton>}
      </span>
    </li>
  );
}

function CommitBox({ state, own, tool, onTool }: { state: LocalChangesState; own?: OwnCommit; tool: Tool | undefined; onTool: (tool: Tool | undefined) => void }) {
  const { data, message, branches } = state;
  const isBusy = state.isBusy || !!own?.isBusy;
  const staged = state.entries.filter(({ side }) => side === "staged").length;
  const isStuck = !data || !!data.pending || data.conflicts.length > 0;
  const branch = data?.branch ?? "HEAD";
  const target = branches?.push_target;
  const watched = usePullWatch(state);
  const pick = (id: string) => (id === "fetch" || id === "pull" || id === "push" ? void state.act({ kind: id }) : onTool(id as Tool));
  const blocker = data ? commitBlocker(data, message, !!own) : "Đang đọc";
  const commit = async (plan?: CommitPlan) => {
    const isDone = await (own ? own.commit(plan) : state.commit([], plan));
    if (isDone && plan?.next === "pull_request") onTool("pull_request");
  };
  const submit = () => !blocker && !isBusy && void commit();
  const choices = data ? commitChoices(data, message, !!own, target ? remotePlace(target.address) : undefined) : [];
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey)) return;
    event.preventDefault();
    submit();
  };
  return (
    <form className="lc-commit" onSubmit={(event) => { event.preventDefault(); submit(); }}>
      <div className="lc-message">
        <textarea aria-label="Nội dung commit" placeholder={state.isDrafting ? "Đang soạn" : "Nội dung commit"} aria-busy={state.isDrafting} rows={2} value={message} onChange={(event) => state.onMessage(event.target.value)} onKeyDown={onKeyDown} />
        {state.isDrafting ? <IconButton label="Dừng soạn" onClick={state.stopDraft}><StopIcon /></IconButton> :
          !message && <IconButton label={state.draft ? "Soạn bằng model tại máy" : "Stage tệp để soạn nội dung"} disabled={!state.draft || isBusy} onClick={state.draft}><SparkIcon /></IconButton>}
      </div>
      {state.unread.length > 0 && <small className="lc-unread" role="status" data-tip={state.unread.join("\n")}>Model chưa đọc hết {count(state.unread.length)} tệp</small>}
      <div>
        <button type="button" className="lc-branch" aria-label="Đổi nhánh" aria-expanded={tool === "switch"} disabled={isStuck || isBusy} data-tip={data?.upstream ? `Theo ${data.upstream}` : "Chưa có upstream"} onClick={() => onTool(tool === "switch" ? undefined : "switch")}>
          <BranchIcon /><b>{data ? data.branch ?? "detached HEAD" : ""}</b>
          {!!data?.ahead && <small aria-label={`Trước ${data.ahead} commit`}>↑{count(data.ahead)}</small>}
          {!!data?.behind && <small aria-label={`Sau ${data.behind} commit`}>↓{count(data.behind)}</small>}
          <ChevronDownIcon />
        </button>
        <MenuButton label="Việc Git khác" className="fl-icon-button" align="end" disabled={!data || isBusy} onPick={pick} items={[
          { id: "history", icon: <ClockIcon />, label: "Lịch sử commit…" },
          { id: "fetch", startsGroup: true, icon: <RefreshIcon />, label: target ? `Fetch ← ${remotePlace(target.address)}` : "Fetch", disabled: !target, tip: target ? undefined : "Repo chưa có remote" },
          { id: "pull", icon: <CloudIcon />, label: "Pull", badge: data?.behind ? `↓${count(data.behind)}` : undefined, disabled: isStuck || !data?.upstream, tip: data?.upstream ?? "Chưa có upstream" },
          { id: "push", icon: <SendIcon />, label: target ? `Push → ${remotePlace(target.address)}` : "Push", badge: data?.ahead ? `↑${count(data.ahead)}` : undefined, disabled: isStuck || !target || !data?.branch, tip: target ? undefined : "Repo chưa có remote" },
          { id: "pull_request", icon: <PullRequestIcon />, label: target ? `Pull request ↔ ${remotePlace(target.address)}` : "Pull request", disabled: !target || !data?.branch, tip: target ? undefined : "Repo chưa có remote" },
          { id: "merge", icon: <BranchIcon />, label: `Merge vào ${branch}…`, disabled: isStuck, startsGroup: true },
          { id: "rebase", icon: <BranchIcon />, label: `Rebase ${branch} lên…`, disabled: isStuck || !data?.branch },
          { id: "stash", icon: <LayersIcon />, label: "Stash…", disabled: isStuck || state.entries.length === 0, startsGroup: true },
          { id: "delete", icon: <TrashIcon />, label: "Xoá nhánh…", isDanger: true, disabled: !branches, startsGroup: true },
        ]}><MoreIcon /></MenuButton>
      </div>
      <div className="lc-split">
        <Button type="submit" variant="primary" icon={<CheckIcon />} disabled={!!blocker || isBusy} data-tip={blocker} data-tip-key="⌘↵">Commit{own ? ` phần của ${own.name}` : staged > 0 && ` ${count(staged)} tệp`}</Button>
        <MenuButton label="Cách commit khác" className="fl-button fl-button-primary" align="end" disabled={!data || isBusy} onPick={(id) => void commit(id === "amend" ? { amend: true } : { next: id as CommitNext })}
          items={choices.map(({ id, label, blocker: reason }) => ({ id, label, icon: CHOICE_ICONS[id], disabled: !!reason, tip: reason, startsGroup: id === "push" || id === "pull_request" }))}><ChevronDownIcon /></MenuButton>
      </div>
      <PullRow watched={watched} onOpen={() => onTool("pull_request")} />
    </form>
  );
}
