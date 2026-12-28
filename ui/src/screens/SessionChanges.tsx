import { useCallback, useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { failureReason, readDiff, readSessionDiff } from "../core";
import type { BranchStatus, DiffFile, SessionDiff } from "../core";
import { worktreeRevision } from "../agentWorkflow";
import { detailStatus, guessOf, lineCounts, missedText, rowKey, sessionRows, sharedWith, shareDiffReads, sumCounts, watchVisibleDiff, type Counts, type DiffSource, type SessionRow } from "../sessionDiff";
import { LineCounts, PathName, StatusLetter } from "./ReviewFiles";
import { AgentIcon, BranchIcon, CloseIcon, FileIcon, PlusIcon, IconButton, MenuButton, RefreshIcon, SegmentedControl } from "../kit";
import "./sessionChanges.css";

type GitRead = () => ReturnType<typeof readDiff>;

interface Props {
  branches: BranchStatus[];
  active: DiffSource;
  others: DiffSource[];
  included: number[];
  toggle: (id: number) => void;
  onSession: (id: number) => void;
  children: ReactNode;
}

export function SessionChanges({ branches, active, others, included, toggle, onSession, children }: Props) {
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
        {sources.map((source) => <SessionFiles onSession={onSession} readGit={readGit} branch={branches.find((item) => item.worktree === source.path)} key={JSON.stringify([source.id,source.path,source.worktree])} source={source} refresh={refresh} actions={source === active && actions} />)}
      </div>
    </div>}
  </section>;
}

function SessionFiles({ source, refresh, branch, readGit, actions, onSession }: { actions: ReactNode; onSession: (id: number) => void; readGit: (tree: string, revision: string) => ReturnType<typeof readDiff>; source: DiffSource; refresh: number; branch?: BranchStatus }) {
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
  const verified = typeof result === "object" ? result : undefined;
  const issue = branch?.files_error ?? branch?.error;
  const rows = sessionRows(id, verified?.files ?? [], issue ? [] : branch?.files ?? []);
  const gitPaths = JSON.stringify(rows.filter((row) => !row.verified).map((row) => row.path));
  const git = useGitFiles(loadGit, gitPaths);
  const counts = lineCounts(rows, Array.isArray(git) ? git : []);
  const reasonOf = (row: SessionRow) => row.verified ? problemText(row.verified.problem)
    : git === undefined ? "Đang đọc Git…" : typeof git === "string" ? git : "Thiếu tệp trong bản so sánh Git";
  const places = [{ branch: undefined as string | undefined, rows }, ...(verified?.elsewhere ?? []).map(({ branch, files }) => ({ branch, rows: sessionRows(id, files, []) }))];
  const place = places.find((entry) => entry.rows.some((row) => rowKey(row.path, entry.branch) === opened));
  const selected = place?.rows.find((row) => rowKey(row.path, place.branch) === opened);
  const list = { id, source, opened, setOpened, onSession, reasonOf };
  return <section className="ws-session-source" aria-label={source.name + " #" + id}>
    <header><strong>{source.name} #{id}</strong><span data-tip={source.path}>{source.branch}</span>{actions}</header>
    {rows.length > 0 && <Totals rows={rows} counts={counts} reasonOf={reasonOf} />}
    {isTracked && result === undefined && <p>Đang kiểm tra…</p>}
    {typeof result === "string" && <p role="alert">{result}</p>}
    {issue && <p role="alert">{issue.message}</p>}
    {(verified || !isTracked) && !issue && !rows.length && <p>Chưa có thay đổi</p>}
    {rows.length > 0 && <FileRows {...list} rows={rows} counts={counts} />}
    {!!verified?.missed_total && <p className="ws-missed" data-tip={missedText(verified)}>Không ghi nhận {verified.missed_total} lần sửa</p>}
    {places.slice(1).map(({ branch: name, rows: files }, index) => {
      const lines = lineCounts(files, []);
      return <section key={name} className="ws-elsewhere" aria-label={"Nhánh " + name}>
        <div className="ws-branch-head"><BranchIcon /><strong data-tip={name}>{name}</strong>
          {verified!.elsewhere[index]!.deleted ? <span>đã xoá</span> : <Totals rows={files} counts={lines} reasonOf={reasonOf} />}</div>
        {files.length > 0 && <FileRows {...list} branch={name} rows={files} counts={lines} />}
      </section>;
    })}
    {!!verified?.branches_omitted && <p>Còn {verified.branches_omitted} nhánh cũ ngoài giới hạn.</p>}
    {!!verified?.omitted && <p>Còn {verified.omitted} tệp ngoài giới hạn nhật ký.</p>}
    {!!branch?.files_omitted && <p>Git còn {branch.files_omitted} tệp ngoài giới hạn.</p>}
    {opened && <FileDetail loadGit={loadGit} key={JSON.stringify([opened, !!selected?.verified, selected?.status])} row={selected} source={source} branch={place?.branch ?? source.branch} close={() => setOpened(undefined)} />}
  </section>;
}

interface RowsProps {
  rows: SessionRow[];
  counts: Map<string, Counts | undefined>;
  reasonOf: (row: SessionRow) => string;
}

function Totals({ rows, counts, reasonOf }: RowsProps) {
  const missing = rows.find((row) => !counts.get(row.path));
  return <div className="ws-file-totals">
    <span>{rows.length} tệp</span>
    <RowCounts counts={sumCounts(counts)} reason={missing && missing.path + ": " + reasonOf(missing)} />
  </div>;
}

function FileRows({ id, source, branch, rows, counts, opened, setOpened, onSession, reasonOf }: RowsProps & { id: number; source: DiffSource; branch?: string; opened?: string; setOpened: (key: string) => void; onSession: (id: number) => void }) {
  return <div className="rv-files"><ul>{rows.map((row) => <li key={row.path} className="rv-file ws-row" data-change={row.status} aria-current={opened === rowKey(row.path, branch) || undefined} onClick={() => setOpened(rowKey(row.path, branch))}>
    <button type="button" data-tip={row.path} aria-haspopup="dialog"><FileIcon /><PathName path={row.path} /></button>
    <SharedMark sessions={sharedWith(id, row, source.peers)} onSession={onSession} />
    <GuessMark tip={guessOf(row, source)} />
    <RowCounts counts={counts.get(row.path)} reason={reasonOf(row)} />
    <StatusLetter file={{status: row.status, old_path: null}} />
  </li>)}</ul></div>;
}

function FileDetail({ row, source, branch, close, loadGit }: { loadGit: GitRead; row?: SessionRow; source: DiffSource; branch: string; close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [git, setGit] = useState<DiffFile | string>();
  const path = row?.path;
  const fromGit = !!row && !row.verified;
  useEffect(() => {
    const element = dialog.current!;
    element.showModal();
    return () => element.close();
  }, []);
  useEffect(() => {
    if (!fromGit || !path) return;
    return watchVisibleDiff(
      () => !document.hidden,
      loadGit,
      ({ data }) => {
        const file = data.report.files.find((entry) => entry.path === path);
        const omitted = data.report.omitted.find((entry) => entry.path === path);
        if (data.mode !== "since_start" || data.fallback_reason) setGit("Mốc so sánh đã đổi. Hãy xem Cả cây.");
        else if (data.report.redacted_lines || data.report.truncated) setGit("Git có dòng bị che hoặc cắt. Hãy xem Cả cây.");
        else setGit(file ?? (omitted ? "Git bỏ qua tệp này: " + omitted.reason : "Tệp đã thay đổi hoặc không còn trong diff."));
      },
      (error) => setGit(failureReason(error)),
    );
  }, [fromGit, path, loadGit]);
  const file = row?.verified;
  const status = row && detailStatus(row.status, typeof git === "object" ? git.status : undefined);
  const lines = typeof git === "object" ? git.hunks.flatMap((hunk) => hunk.lines) : [];
  return <dialog ref={dialog} className="ws-session-detail" aria-label={path ?? "Thay đổi"} onCancel={(event) => { event.preventDefault(); close(); }} onKeyDown={(event) => event.stopPropagation()}>
    <header>
      {status && <StatusLetter file={{status: status.status, old_path: typeof git === "object" ? git.old_path : null}} />}
      <strong>{path}</strong>
      {file && !file.problem && <LineCounts added={file.added_total} removed={file.removed_total} />}
      {lines.length > 0 && <LineCounts added={lines.filter((line) => line.kind === "+").length} removed={lines.filter((line) => line.kind === "-").length} />}
      <IconButton label="Đóng chi tiết" onClick={close}><CloseIcon /></IconButton>
    </header>
    <p>{branch} · {fromGit ? guessOf(row, source) ?? "Git từ lúc bắt đầu, có thể gồm phần sửa tay" : [source.name + " #" + source.id, row && guessOf(row, source)].filter(Boolean).join(" · ")}</p>
    {status?.changed && row && <p>Danh sách ghi <StatusLetter file={{status: row.status, old_path: null}} />. Git so với mốc đầu ghi <StatusLetter file={{status: status.status, old_path: null}} />.</p>}
    {!row ? <p>Tệp không còn trong danh sách.</p> : file ?
      file.problem ? <p>{problemText(file.problem)}</p>
      : !file.added_total && !file.removed_total ? <p>Không còn thay đổi của phiên này.</p>
      : <div className="ws-session-code">{(["removed", "added"] as const).map((kind) =>
        file[kind].map(([line, text]) => <div key={kind + line} className={"fl-code-" + kind}><span>{line} {kind === "added" ? "+" : "−"}</span><code>{text}</code></div>))}</div>
      : git === undefined ? <p>Đang đọc Git…</p> : typeof git === "string" ? <p>{git}</p>
      : !git.hunks.length ? <p>Git không có dòng nào để hiển thị.</p>
      : <div className="ws-session-code">{git.hunks.map((hunk, index) => <section key={index}>
        <p>{hunk.header}</p>
        {hunk.lines.map((line, i) => <div key={i} className={line.kind === "+" ? "fl-code-added" : line.kind === "-" ? "fl-code-removed" : ""}>
          <span>{line.new_line ?? line.old_line} {line.kind}</span><code>{line.text}</code>
        </div>)}
      </section>)}</div>}
  </dialog>;
}

function useGitFiles(loadGit: GitRead, paths: string) {
  const [files, setFiles] = useState<DiffFile[] | string>();
  useEffect(() => {
    if (paths === "[]") return;
    let cancelled = false;
    loadGit().then(({ data }) => {
      if (cancelled) return;
      const complete = data.mode === "since_start" && !data.fallback_reason && !data.report.truncated && !data.report.redacted_lines;
      setFiles(complete ? data.report.files : "Không đủ dữ liệu so với mốc đầu");
    }).catch((error) => { if (!cancelled) setFiles(failureReason(error)); });
    return () => { cancelled = true; };
  }, [loadGit, paths]);
  return files;
}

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
