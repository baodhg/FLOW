import { useCallback, useEffect, useState } from "react";
import type { ReactNode } from "react";
import { failureReason, readDiff, readSessionDiff } from "../core";
import type { BranchStatus, DiffReport, OmittedFile, SessionDiff } from "../core";
import { worktreeRevision } from "../agentWorkflow";
import { unreadTip } from "../omitted";
import { guessOf, lineCounts, missedText, rowKey, seenMark, sessionRows, sharedWith, shareDiffReads, sumCounts, unreadable, watchVisibleDiff, type Counts, type DiffSource, type SessionRow } from "../sessionDiff";
import { LineCounts, OmittedMark, PathName, StatusLetter } from "./ReviewFiles";
import { AgentIcon, BranchIcon, CheckIcon, ChevronDownIcon, CommitIcon, FileIcon, PlusIcon, IconButton, MenuButton, RefreshIcon, SegmentedControl } from "../kit";
import { SessionCommit } from "./SessionCommit";
import { SessionDiffDialog } from "./SessionDiffDialog";
import type { DialogView } from "./SessionDiffDialog";
import "./sessionChanges.css";
import "./sessionDiffDialog.css";

type GitRead = () => ReturnType<typeof readDiff>;

interface Props {
  branches: BranchStatus[];
  active: DiffSource;
  others: DiffSource[];
  included: number[];
  toggle: (id: number) => void;
  onSession: (id: number) => void;
  view: DialogView;
  children: ReactNode;
}

export function SessionChanges({ branches, active, others, included, toggle, onSession, view, children }: Props) {
  const [mode, setMode] = useState<"session" | "tree">("session");
  const [readGit] = useState(() => shareDiffReads((tree) => readDiff(tree, "since_start")));
  const [refresh, setRefresh] = useState(0);
  const sources = [active, ...others.filter((source) => included.includes(source.id))];
  const actions = <>
    <MenuButton label="Xem cùng phiên khác" className="fl-icon-button" align="end" disabled={!others.length}
      items={others.map((source) => ({ id: String(source.id), icon: <BranchIcon />, label: source.branch, badge: source.name + " #" + source.id, tip: source.path, disabled: sources.length >= 4 && !included.includes(source.id), checked: included.includes(source.id) }))}
      onPick={(id) => toggle(Number(id))}>
      <PlusIcon />
    </MenuButton>
    <IconButton label="Đọc lại thay đổi của phiên" onClick={() => setRefresh((value) => value + 1)}><RefreshIcon /></IconButton>
  </>;
  return <section className="ws-session-changes" aria-label="Thay đổi theo phiên">
    <SegmentedControl label="Phạm vi thay đổi" value={mode} onChange={setMode}
      options={[{ value: "session", label: "Theo phiên" }, { value: "tree", label: "Cả cây" }]} />
    {mode === "tree" ? children : <div className="fl-card ws-session-diffs">
      <div className="ws-session-scroll">
        {sources.map((source) => <SessionFiles view={view} onSession={onSession} readGit={readGit} branch={branches.find((item) => item.worktree === source.path)} key={JSON.stringify([source.id,source.path,source.worktree])} source={source} refresh={refresh} actions={source === active && actions} />)}
      </div>
    </div>}
  </section>;
}

function SessionFiles({ source, refresh, branch, readGit, actions, onSession, view }: { view: DialogView; actions: ReactNode; onSession: (id: number) => void; readGit: (tree: string, revision: string) => ReturnType<typeof readDiff>; source: DiffSource; refresh: number; branch?: BranchStatus }) {
  const [result, setResult] = useState<SessionDiff | string>();
  const { id, worktree, isTracked } = source;
  useEffect(() => {
    if (!isTracked) return setResult(undefined);
    return watchVisibleDiff(
      () => !document.hidden,
      () => readSessionDiff(id, worktree),
      setResult,
      (error) => setResult(failureReason(error)),
    );
  }, [id, worktree, isTracked, refresh]);
  const revision = JSON.stringify([source.path, worktreeRevision(branch), refresh]);
  const loadGit = useCallback(() => readGit(worktree, revision), [readGit, worktree, revision]);
  const [opened, setOpened] = useState<string>();
  const [isCommitting, setCommitting] = useState(false);
  const commitLabel = isTracked ? `Commit phần của ${source.name} #${id}` : "Commit…";
  const verified = typeof result === "object" ? result : undefined;
  const issue = branch?.files_error ?? branch?.error;
  const rows = sessionRows(id, verified?.files ?? [], issue ? [] : branch?.files ?? []);
  const gitPaths = JSON.stringify(rows.filter((row) => !row.verified).map((row) => row.path));
  const git = useGitFiles(loadGit, gitPaths);
  const read = typeof git === "object" ? git : undefined;
  const hidden = new Map(read?.omitted.map((file) => [file.path, file]));
  const counts = lineCounts(rows, read?.files ?? [], read?.omitted);
  const reasonOf = (row: SessionRow) => row.verified ? problemText(row.verified.problem)
    : git === undefined ? "Đang đọc Git…" : typeof git === "string" ? git : hidden.has(row.path) ? unreadTip(hidden.get(row.path)!) : "Thiếu tệp trong bản so sánh Git";
  const places = [{ branch: undefined as string | undefined, rows }, ...(verified?.elsewhere ?? []).map(({ branch, files }) => ({ branch, rows: sessionRows(id, files, []) }))];
  const entries = places.flatMap((place) => place.rows.map((row) => ({ key: rowKey(row.path, place.branch), row, branch: place.branch })));
  const seenKey = (key: string) => JSON.stringify([source.path, id, key]);
  const isSeen = (key: string, row: SessionRow) => view.seen[seenKey(key)] === seenMark(row);
  const list = { isSeen, id, source, opened, setOpened, onSession, reasonOf };
  const groups = places.map((place, index) => {
    const isDeleted = index > 0 && verified!.elsewhere[index - 1]!.deleted;
    const lines = index > 0 ? lineCounts(place.rows, []) : counts;
    return <BranchGroup key={place.branch ?? ""} name={place.branch ?? source.branch} isCurrent={index === 0} holdsOpened={place.rows.some((row) => rowKey(row.path, place.branch) === opened)}
      total={isDeleted ? "đã xoá" : place.rows.length > 0 && <Totals rows={place.rows} counts={lines} reasonOf={reasonOf} />}>
      {place.rows.length > 0 && <FileRows {...list} hidden={index > 0 ? undefined : hidden} branch={place.branch} rows={place.rows} counts={lines} />}
    </BranchGroup>;
  });
  return <><section className="ws-session-source" aria-label={source.name + " #" + id}>
    <header><strong>{source.name} #{id}</strong><span data-tip={source.path}>{baseName(source.path)}</span>{rows.length > 0 && <IconButton label={commitLabel} aria-haspopup="dialog" onClick={() => setCommitting(true)}><CommitIcon /></IconButton>}{actions}</header>
    {groups[0]}
    {isTracked && result === undefined && <p>Đang kiểm tra…</p>}
    {typeof result === "string" && <p role="alert">{result}</p>}
    {issue && <p role="alert">{issue.message}</p>}
    {(verified || !isTracked) && !issue && !rows.length && <p>Chưa có thay đổi</p>}
    {!!verified?.missed_total && <p className="ws-missed" data-tip={missedText(verified)}>Không ghi nhận {verified.missed_total} lần sửa</p>}
    {groups.slice(1)}
    {!!verified?.branches_omitted && <p>Còn {verified.branches_omitted} nhánh cũ ngoài giới hạn.</p>}
    {!!verified?.omitted && <p>Còn {verified.omitted} tệp ngoài giới hạn nhật ký.</p>}
    {!!branch?.files_omitted && <p>Git còn {branch.files_omitted} tệp ngoài giới hạn.</p>}
  </section>
    {isCommitting && <SessionCommit source={source} guessed={rows.filter((row) => !row.verified).map((row) => row.path)} modelServer={view.modelServer} mode={view.mode} onMode={view.onMode} onOpenFile={view.onOpenFile} onClose={() => setCommitting(false)} />}
    {opened && <SessionDiffDialog {...view} commitLabel={commitLabel} onCommit={() => { setOpened(undefined); setCommitting(true); }} isSeen={isSeen} onSeen={(key, row) => view.onSeen(seenKey(key), isSeen(key, row) ? undefined : seenMark(row))} source={source} entries={entries} opened={opened} onOpen={setOpened} onClose={() => setOpened(undefined)} loadGit={loadGit}>
      {rows.length > 0 ? groups : groups.slice(1)}
    </SessionDiffDialog>}
  </>;
}

function BranchGroup({ name, isCurrent, holdsOpened, total, children }: { name: string; isCurrent: boolean; holdsOpened: boolean; total: ReactNode; children: ReactNode }) {
  const [isOpen, setOpen] = useState(true);
  useEffect(() => {
    if (holdsOpened) setOpen(true);
  }, [holdsOpened]);
  return <section className="ws-branch" aria-label={"Nhánh " + name}>
    <button type="button" className="ws-branch-head" aria-expanded={isOpen} disabled={!children} onClick={() => setOpen(!isOpen)}>
      <ChevronDownIcon />
      <span role="img" aria-label={isCurrent ? "Nhánh đang đứng" : "Nhánh khác"} data-tip={isCurrent ? "Nhánh đang đứng" : "Nhánh khác"} data-current={isCurrent || undefined}><BranchIcon /></span>
      <strong data-tip-overflow="">{name}</strong>
      <i />{total}
    </button>
    {isOpen && children}
  </section>;
}

interface RowsProps {
  rows: SessionRow[];
  counts: Map<string, Counts | undefined>;
  reasonOf: (row: SessionRow) => string;
}

function Totals({ rows, counts, reasonOf }: RowsProps) {
  const missing = rows.find((row) => counts.has(row.path) && !counts.get(row.path));
  const uncounted = rows.filter((row) => !counts.has(row.path)).map((row) => row.path);
  return <span className="ws-file-totals" data-tip={uncounted.length > 0 ? "Không tính dòng: " + uncounted.join(", ") : undefined}>
    <span>{rows.length} tệp</span>
    <RowCounts counts={sumCounts(counts)} reason={missing && missing.path + ": " + reasonOf(missing)} />
  </span>;
}

function FileRows({ hidden, isSeen, id, source, branch, rows, counts, opened, setOpened, onSession, reasonOf }: RowsProps & { hidden?: Map<string, OmittedFile>; isSeen: (key: string, row: SessionRow) => boolean; id: number; source: DiffSource; branch?: string; opened?: string; setOpened: (key: string) => void; onSession: (id: number) => void }) {
  return <div className="rv-files"><ul>{rows.map((row) => <li key={row.path} className="rv-file ws-row" data-change={row.status} aria-current={opened === rowKey(row.path, branch) || undefined} onClick={() => setOpened(rowKey(row.path, branch))}>
    <button type="button" data-tip={row.path} aria-haspopup="dialog"><FileIcon /><PathName path={row.path} /></button>
    {isSeen(rowKey(row.path, branch), row) && <span className="ws-seen" role="img" aria-label="Đã xem" data-tip="Đã xem"><CheckIcon /></span>}
    <SharedMark sessions={sharedWith(id, row, source.peers)} onSession={onSession} />
    <GuessMark tip={guessOf(row, source)} />
    {unreadable(row, hidden?.get(row.path)) ? <OmittedMark item={{ ...hidden!.get(row.path)!, status: row.status }} /> : <>
      <RowCounts counts={counts.get(row.path)} reason={reasonOf(row)} />
      <StatusLetter file={{status: row.status, old_path: null}} />
    </>}
  </li>)}</ul></div>;
}

function useGitFiles(loadGit: GitRead, paths: string) {
  const [files, setFiles] = useState<Pick<DiffReport, "files" | "omitted"> | string>();
  useEffect(() => {
    if (paths === "[]") return;
    let cancelled = false;
    loadGit().then(({ data }) => {
      if (cancelled) return;
      const complete = data.mode === "since_start" && !data.fallback_reason && !data.report.truncated && !data.report.redacted_lines;
      setFiles(complete ? data.report : "Không đủ dữ liệu so với mốc đầu");
    }).catch((error) => { if (!cancelled) setFiles(failureReason(error)); });
    return () => { cancelled = true; };
  }, [loadGit, paths]);
  return files;
}

const baseName = (path: string) => path.slice(path.lastIndexOf("/") + 1);

const problemText = (problem: string | null) => problem === "Limit" ? "Tệp vượt giới hạn hiển thị" : "Không xác minh được bản hiện tại";

function RowCounts({ counts, reason = "Chưa đủ dữ liệu" }: { counts?: Counts; reason?: string }) {
  return counts ? <LineCounts {...counts} /> : <span className="ws-no-counts" role="img" aria-label={reason} data-tip={reason}>—</span>;
}

function GuessMark({ tip }: { tip?: string }) {
  return tip ? <span className="ws-guess" role="img" aria-label={tip} data-tip={tip} /> : null;
}

function SharedMark({ sessions, onSession }: { sessions: { id: number; name: string }[]; onSession: (id: number) => void }) {
  if (sessions.length === 0) return null;
  const label = "Cùng sửa: " + sessions.map(({ name }) => name).join(", ");
  const mark = <><AgentIcon />{sessions.length}</>;
  return <span className="ws-coedit" onClick={(event) => event.stopPropagation()}>
    {sessions.length === 1
      ? <button type="button" aria-label={label} data-tip={label} onClick={() => onSession(sessions[0]!.id)}>{mark}</button>
      : <MenuButton label={label} tip={label} className="" align="end" items={sessions.map(({ id, name }) => ({ id: String(id), icon: <AgentIcon />, label: name }))} onPick={(id) => onSession(Number(id))}>{mark}</MenuButton>}
  </span>;
}
