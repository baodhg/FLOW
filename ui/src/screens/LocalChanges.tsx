import { useState } from "react";
import type { ReactNode, KeyboardEvent } from "react";
import type { Branches, GitAction, LocalChanges as LocalChangesData, PendingOperation } from "../core";
import type { BranchPurpose } from "../gitBranches";
import { remotePlace, stashName } from "../gitBranches";
import { isSubmodule } from "../diffKinds";
import { count, exactTime } from "../format";
import { BranchIcon, Button, CheckIcon, ChevronDownIcon, ClockIcon, CloseIcon, CloudIcon, EyeOffIcon, FileIcon, FileLockIcon, IconButton, LayersIcon, MenuButton, MinusIcon, MoreIcon, OpenFileIcon, PlusIcon, PullRequestIcon, RefreshIcon, SendIcon, SparkIcon, StopIcon, TrashIcon, UndoIcon } from "../kit";
import { canIgnore, menuInputOf, commitBlocker, isSecret, isUntracked, wholePick } from "../localChanges";
import type { ChangeEntry, ChangeSide } from "../localChanges";
import type { DiffMode } from "../kit";
import { HistoryDialog } from "./HistoryDialog";
import { PullDialog } from "./PullDialog";
import { PullRow } from "./PullParts";
import { BranchPicker, StashForm } from "./BranchPicker";
import { LineCounts, PathName, OmittedMark, StatusLetter } from "./ReviewFiles";
import { toReviewFile } from "./reviewFile";
import type { LocalChangesState } from "./useLocalChanges";
import { useFileMenu } from "./useFileMenu";
import type { FilePlaces } from "./useFileMenu";
import { usePullWatch } from "./usePullWatch";
import "./localChanges.css";

const PENDING: Record<PendingOperation, string> = { merge: "Đang merge", rebase: "Đang rebase", cherry_pick: "Đang cherry-pick", revert: "Đang revert" };
const LEFT = "Còn dòng chưa rõ tác giả hoặc đã che";
const TITLES: Record<ChangeSide, string> = { staged: "Đã stage", unstaged: "Chưa stage" };

interface Props {
  state: LocalChangesState;
  opened?: string;
  onOpen: (key: string) => void;
  places: FilePlaces;
  onLeave?: () => void;
  notice?: ReactNode;
  left?: string[];
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
}

type Tool = BranchPurpose | "stash" | "history" | "pull_request";

export function LocalChanges({ state, opened, onOpen, places, onLeave = () => {}, notice, left, mode, onMode }: Props) {
  const { data, entries, problem, branches, waiting } = state;
  const [tool, setTool] = useState<Tool>();
  const act = (action: GitAction) => {
    setTool(undefined);
    void state.act(action);
  };
  const openFile = (path: string) => {
    onLeave();
    places.onOpenFile(state.worktree, path);
  };
  const menu = useFileMenu(state.worktree, places, onLeave);
  const staged = entries.filter(({ side }) => side === "staged");
  const unstaged = entries.filter(({ side }) => side === "unstaged");
  return (
    <div className="lc-root">
      <CommitBox state={state} staged={staged.length} tool={tool} onTool={setTool} />
      {tool === "stash" && <StashForm onStash={(message) => act({ kind: "stash", message })} onClose={() => setTool(undefined)} />}
      {tool === "history" && <HistoryDialog state={state} mode={mode} onMode={onMode} onAct={act} onClose={() => setTool(undefined)} />}
      {tool === "pull_request" && branches?.push_target && <PullDialog state={state} place={remotePlace(branches.push_target.address)} onClose={() => setTool(undefined)} />}
      {tool && tool !== "stash" && tool !== "history" && tool !== "pull_request" && branches && <BranchPicker key={tool} branches={branches} current={data?.branch ?? null} purpose={tool} onPick={act} onClose={() => setTool(undefined)} />}
      {state.doing && <p className="lc-empty" role="status">{state.doing}</p>}
      {waiting && (
        <div className="lc-wait" role="alertdialog" aria-label={waiting.lost > 0 ? "Xoá nhánh" : "Agent đang chạy"}>
          <span>{waiting.lost > 0 ? `${count(waiting.lost)} commit chỉ có ở ${"branch" in waiting.action ? waiting.action.branch : ""}` : `${waiting.agents.map(({ id, name }) => `${name} #${id}`).join(", ")} đang chạy trong cây này`}</span>
          <Button variant="danger" icon={waiting.lost > 0 ? <TrashIcon /> : <CheckIcon />} autoFocus onClick={() => void state.act(waiting.action, true)}>{waiting.lost > 0 ? "Vẫn xoá" : "Vẫn làm"}</Button>
          <IconButton label="Thôi" onClick={state.dismiss}><CloseIcon /></IconButton>
        </div>
      )}
      {data?.pending && <PendingBar pending={data.pending} state={state} />}
      {problem && <p className="lc-problem" role="alert">{problem}</p>}
      {data && data.secrets.length > 0 && <SecretNotice key={data.secrets.map(({ path }) => path).join("\n")} secrets={data.secrets} state={state} />}
      {notice}
      {menu.view}
      <UndoRow state={state} />
      {data && data.conflicts.length > 0 && (
        <section aria-label="Xung đột">
          <div className="lc-title"><b>Xung đột</b><em>{count(data.conflicts.length)}</em></div>
          <ul>{data.conflicts.map((path) => <ConflictRow key={path} path={path} state={state} onOpenFile={openFile} />)}</ul>
        </section>
      )}
      <Section side="staged" entries={staged} menu={menu.show} onOpenFile={openFile} state={state} opened={opened} onOpen={onOpen} />
      <Section side="unstaged" entries={unstaged} left={left} menu={menu.show} onOpenFile={openFile} state={state} opened={opened} onOpen={onOpen} />
      {!!branches?.stashes.length && (
        <section aria-label="Stash">
          <div className="lc-title"><b>Stash</b><em>{count(branches.stashes.length)}</em></div>
          <ul>{branches.stashes.map((stash, index) => <StashRow key={stash.commit} name={`stash@{${index}}`} stash={stash} isBusy={state.isBusy} onAct={act} />)}</ul>
        </section>
      )}
      {data && entries.length === 0 && data.conflicts.length === 0 && <p className="lc-empty">Không có thay đổi chưa commit</p>}
    </div>
  );
}

export function UndoRow({ state }: { state: LocalChangesState }) {
  const { undoable } = state;
  if (!undoable) return null;
  return (
    <p className="lc-undo" role="status">
      {"id" in undoable ? <span data-tip={undoable.paths.join("\n")}>Đã bỏ {undoable.paths.length === 1 ? undoable.paths[0]!.split("/").at(-1) : `${count(undoable.paths.length)} tệp`}</span> : <span data-tip-overflow="">Đã xoá {undoable.label}</span>}
      <Button icon={<UndoIcon />} disabled={state.isBusy} onClick={() => void state.undo()}>Hoàn tác</Button>
    </p>
  );
}

function SecretNotice({ secrets, state }: { secrets: LocalChangesData["secrets"]; state: LocalChangesState }) {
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

function StashRow({ name, stash: { commit, message, created_at }, isBusy, onAct }: { name: string; stash: Branches["stashes"][number]; isBusy: boolean; onAct: (action: GitAction) => void }) {
  const [isAsking, setAsking] = useState(false);
  return (
    <li className="rv-file lc-stash" data-tip={`${name}: ${message}\n${exactTime(created_at * 1000)}`}>
      <LayersIcon /><code>{name}</code><b>{stashName(message)}</b>
      {isAsking ? <Question label="Drop" onYes={() => onAct({ kind: "drop_stash", commit })} onNo={() => setAsking(false)} /> : <>
        <IconButton isDanger label={`Drop ${name}`} disabled={isBusy} onClick={() => setAsking(true)}><TrashIcon /></IconButton>
        <IconButton label={`Pop ${name}`} disabled={isBusy} onClick={() => onAct({ kind: "unstash", commit })}><UndoIcon /></IconButton>
      </>}
    </li>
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

function CommitBox({ state, staged, tool, onTool }: { state: LocalChangesState; staged: number; tool: Tool | undefined; onTool: (tool: Tool | undefined) => void }) {
  const { data, message, isBusy, branches } = state;
  const isStuck = !data || !!data.pending || data.conflicts.length > 0;
  const branch = data?.branch ?? "HEAD";
  const target = branches?.push_target;
  const watched = usePullWatch(state);
  const pick = (id: string) => (id === "fetch" || id === "pull" || id === "push" ? void state.act({ kind: id }) : onTool(id as Tool));
  const blocker = data ? commitBlocker(data, message) : "Đang đọc";
  const commit = () => !blocker && !isBusy && void state.commit();
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey)) return;
    event.preventDefault();
    commit();
  };
  return (
    <form className="lc-commit" onSubmit={(event) => { event.preventDefault(); commit(); }}>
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
        <Button type="submit" variant="primary" icon={<CheckIcon />} disabled={!!blocker || isBusy} data-tip={blocker} data-tip-key="⌘↵">Commit{staged > 0 && ` ${count(staged)} tệp`}</Button>
      </div>
      <PullRow watched={watched} onOpen={() => onTool("pull_request")} />
    </form>
  );
}

function Section({ side, entries, left, state, opened, onOpen, onOpenFile, menu }: { onOpenFile: (path: string) => void; menu: ReturnType<typeof useFileMenu>["show"]; side: ChangeSide; entries: ChangeEntry[]; left?: string[]; state: LocalChangesState; opened?: string; onOpen: (key: string) => void }) {
  const [isOpen, setOpen] = useState(true);
  const [asked, setAsked] = useState<string>();
  const [untracking, setUntracking] = useState<string>();
  if (entries.length === 0) return null;
  const isStaged = side === "staged";
  const usual = isStaged ? entries : entries.filter((entry) => !isSecret(entry));
  const secret = entries.length - usual.length;
  const move = isStaged ? state.unstage : state.stage;
  const droppable = usual.filter(({ file }) => !isSubmodule(file));
  const discard = (chosen: ChangeEntry[]) => {
    setAsked(undefined);
    void state.discardPicks(chosen.map(wholePick));
  };
  const ALL = "";
  return (
    <section aria-label={TITLES[side]}>
      <div className="lc-title">
        <button type="button" className="rv-group" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}><ChevronDownIcon /><b>{TITLES[side]}</b></button>
        {asked === ALL ? <Question onYes={() => discard(droppable)} onNo={() => setAsked(undefined)} /> : <>
          {!isStaged && <IconButton isDanger label={droppable.length < usual.length ? `Bỏ mọi thay đổi, trừ ${usual.length - droppable.length} submodule` : "Bỏ mọi thay đổi"} disabled={state.isBusy || droppable.length === 0} onClick={() => setAsked(ALL)}><TrashIcon /></IconButton>}
          <IconButton label={isStaged ? "Bỏ stage tất cả" : secret > 0 ? `Stage tất cả, trừ ${secret} tệp có thể chứa secret` : "Stage tất cả"} disabled={state.isBusy || usual.length === 0} onClick={() => void move(usual.map(wholePick))}>{isStaged ? <MinusIcon /> : <PlusIcon />}</IconButton>
          <em>{count(entries.length)}</em>
        </>}
      </div>
      {isOpen && (
        <ul>
          {entries.map((entry) => {
            const input = menuInputOf([entry], { path: entry.path });
            const ignore = () => (isUntracked(entry) ? void state.ignore([entry.path]) : setUntracking(entry.path));
            const toggle = () => void move([wholePick(entry)]);
            return <li key={entry.key} className="rv-file lc-file" aria-current={entry.key === opened || undefined} onClick={() => onOpen(entry.key)}
              onContextMenu={(event) => menu(event, entry.path, input, { "open-changes": () => onOpen(entry.key), discard: () => setAsked(entry.path), stage: toggle, unstage: toggle, ignore })}>
              <button type="button" aria-haspopup="dialog" data-tip={entry.path}><FileIcon /><PathName path={entry.path} /></button>
              {untracking === entry.path ? <Question label="git rm --cached" icon={<EyeOffIcon />} onYes={() => { setUntracking(undefined); void state.ignore([entry.path]); }} onNo={() => setUntracking(undefined)} /> : asked === entry.path ? <Question onYes={() => discard([entry])} onNo={() => setAsked(undefined)} /> : <>
                <span className="lc-actions" onClick={(event) => event.stopPropagation()}>
                  {canIgnore(entry) && <IconButton label={`Add ${entry.path} to .gitignore`} disabled={state.isBusy} onClick={ignore}><EyeOffIcon /></IconButton>}
                  {!input.isDeleted && !input.isHidden && !isSubmodule(entry.file) && <IconButton label={`Open File ${entry.path}`} onClick={() => onOpenFile(entry.path)}><OpenFileIcon /></IconButton>}
                  {input.canDiscard && <IconButton isDanger label={`Discard Changes ${entry.path}`} disabled={state.isBusy} onClick={() => setAsked(entry.path)}><TrashIcon /></IconButton>}
                  <IconButton label={`${isStaged ? "Unstage" : "Stage"} Changes ${entry.path}`} disabled={state.isBusy} onClick={toggle}>{isStaged ? <MinusIcon /> : <PlusIcon />}</IconButton>
                </span>
                {left?.includes(entry.path) && <span className="ws-guess" role="img" aria-label={LEFT} data-tip={LEFT} />}
                <EntryMark entry={entry} />
              </>}
            </li>;
          })}
        </ul>
      )}
    </section>
  );
}

function EntryMark({ entry }: { entry: ChangeEntry }) {
  if (!entry.file) return entry.omitted && <OmittedMark item={entry.omitted} />;
  const { added, removed } = toReviewFile(entry.file);
  return <><LineCounts added={added} removed={removed} /><StatusLetter file={entry.file} /></>;
}

export function Question({ label = "Bỏ", icon = <TrashIcon />, onYes, onNo }: { label?: string; icon?: ReactNode; onYes: () => void; onNo: () => void }) {
  return (
    <span className="lc-question" role="group" aria-label={`${label}?`} onClick={(event) => event.stopPropagation()}>
      <Button variant="danger" icon={icon} autoFocus onClick={onYes}>{label}</Button>
      <IconButton label="Giữ lại" onClick={onNo}><CloseIcon /></IconButton>
    </span>
  );
}
