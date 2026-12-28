import { useCallback, useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { failureReason, readDiff, readSessionDiff } from "../core";
import type { BranchStatus, DiffFile, SessionDiff } from "../core";
import { worktreeRevision } from "../agentWorkflow";
import { detailStatus, fileTotals, sessionRows, shareDiffReads, watchVisibleDiff, type DiffSource, type SessionRow } from "../sessionDiff";
import { LineCounts, PathName, StatusLetter } from "./ReviewFiles";
import { ClockIcon, CloseIcon, FileIcon, BranchIcon, ChevronDownIcon, IconButton, MenuButton, RefreshIcon, SegmentedControl } from "../kit";
import "./sessionChanges.css";

type GitRead = () => ReturnType<typeof readDiff>;

interface Props {
  branches: BranchStatus[];
  active: DiffSource;
  others: DiffSource[];
  included: number[];
  toggle: (id: number) => void;
  children: ReactNode;
}

export function SessionChanges({ branches, active, others, included, toggle, children }: Props) {
  const [mode, setMode] = useState<"session" | "tree">("session");
  const [readGit] = useState(() => shareDiffReads((tree) => readDiff(tree, "since_start")));
  const [refresh, setRefresh] = useState(0);
  const sources = [active, ...others.filter((source) => included.includes(source.id))];
  return <section className="ws-session-changes" aria-label="Thay đổi theo phiên">
    <SegmentedControl label="Phạm vi thay đổi" value={mode} onChange={setMode}
      options={[{ value: "session", label: "Theo phiên" }, { value: "tree", label: "Cả cây" }]} />
    {mode === "tree" ? children : <div className="fl-card ws-session-diffs">
      <div className="ws-session-tools">
        <MenuButton label="Chọn phiên xem cùng" className="fl-scope rv-compare" disabled={!others.length}
          items={others.map((source) => ({ id: String(source.id), icon: <BranchIcon />, label: source.branch, badge: source.name + " #" + source.id, tip: source.path, disabled: sources.length >= 4 && !included.includes(source.id), checked: included.includes(source.id) }))}
          onPick={(id) => toggle(Number(id))}>
          <BranchIcon /><b>{sources.length === 1 ? "Xem cùng phiên khác" : sources.length + " phiên"}</b><ChevronDownIcon />
        </MenuButton>
        <IconButton label="Đọc lại thay đổi của phiên" onClick={() => setRefresh((value) => value + 1)}><RefreshIcon /></IconButton>
      </div>
      <div className="ws-session-scroll">
        {sources.map((source) => <SessionFiles readGit={readGit} branch={branches.find((item) => item.worktree === source.path)} key={JSON.stringify([source.id,source.path,source.worktree])} source={source} refresh={refresh} />)}
      </div>
    </div>}
  </section>;
}

function SessionFiles({ source, refresh, branch, readGit }: { readGit: (tree: string, revision: string) => ReturnType<typeof readDiff>; source: DiffSource; refresh: number; branch?: BranchStatus }) {
  const [result, setResult] = useState<SessionDiff | string>();
  const { id, worktree } = source;
  useEffect(() => watchVisibleDiff(
    () => !document.hidden,
    () => readSessionDiff(id, worktree),
    setResult,
    (error) => setResult(failureReason(error)),
  ), [id, worktree, refresh]);
  const revision = JSON.stringify([source.path, worktreeRevision(branch), refresh]);
  const loadGit = useCallback(() => readGit(worktree, revision), [readGit, worktree, revision]);
  const [opened, setOpened] = useState<string>();
  const verified = typeof result === "object" ? result : undefined;
  const issue = branch?.files_error ?? branch?.error;
  const rows = sessionRows(id, verified?.files ?? [], issue ? [] : branch?.files ?? []);
  const groups = [rows.filter((row) => row.verified), rows.filter((row) => !row.verified)];
  const selected = rows.find((row) => row.path === opened);
  return <section className="ws-session-source" aria-label={source.name + " #" + id}>
    <header><strong>{source.name} #{id}</strong><span title={source.path}>{source.branch}</span></header>
    {rows.length > 0 && <div className="ws-file-totals">
      <strong>{rows.length} tệp</strong>
      <LineSummary key={JSON.stringify([revision, groups[1]!.map(row => row.path)])} rows={rows} loadGit={loadGit} />
    </div>}
    {result === undefined && <p>Đang kiểm tra…</p>}
    {typeof result === "string" && <p role="alert">{result}</p>}
    {issue && <p role="alert">{issue.message}</p>}
    {verified && !rows.length && <p>Chưa có thay đổi. Desk tự ghi nhận các bản vá đã xác minh.</p>}
    {groups.map((group, i) => group.length > 0 && <div className="rv-files" key={i}>
      <h4>
        {i === 0 ? <><ClockIcon />Nhật ký phiên</> : <><BranchIcon />Git <small>· Chưa xác minh tác giả</small></>}
        <span>{group.length}</span>
      </h4>
      <ul>{group.map((row) => <li key={row.path}>
        <button type="button" className="rv-file" data-change={row.status} title={row.path} aria-haspopup="dialog" aria-current={opened === row.path || undefined} onClick={() => setOpened(row.path)}>
          <FileIcon /><PathName path={row.path} />
          {row.verified?.problem ? <em>?</em> : row.verified ? <LineCounts added={row.verified.added.length} removed={row.verified.removed.length} />
            : row.sessions.length > 1 && <em title={row.sessions.map((id) => "#" + id).join(", ")}>{row.sessions.length} phiên</em>}
          <StatusLetter file={{status: row.status, old_path: null}} />
        </button>
      </li>)}</ul>
    </div>)}
    {!!verified?.omitted && <p>Còn {verified.omitted} tệp ngoài giới hạn nhật ký.</p>}
    {!!branch?.files_omitted && <p>Git còn {branch.files_omitted} tệp ngoài giới hạn.</p>}
    {opened && <FileDetail loadGit={loadGit} key={JSON.stringify([opened, !!selected?.verified, selected?.status])} row={selected} source={source} close={() => setOpened(undefined)} />}
  </section>;
}

function FileDetail({ row, source, close, loadGit }: { loadGit: GitRead; row?: SessionRow; source: DiffSource; close: () => void }) {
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
      {file && !file.problem && <LineCounts added={file.added.length} removed={file.removed.length} />}
      {lines.length > 0 && <LineCounts added={lines.filter((line) => line.kind === "+").length} removed={lines.filter((line) => line.kind === "-").length} />}
      <IconButton label="Đóng chi tiết" onClick={close}><CloseIcon /></IconButton>
    </header>
    <p>{source.branch} · {fromGit ? "Git từ lúc bắt đầu · Chưa xác minh tác giả" : source.name + " #" + source.id}</p>
    {status?.changed && row && <p>Danh sách ghi <StatusLetter file={{status: row.status, old_path: null}} />. Git so với mốc đầu ghi <StatusLetter file={{status: status.status, old_path: null}} />.</p>}
    {!row ? <p>Tệp không còn trong danh sách.</p> : file ?
      file.problem ? <p>{file.problem === "Limit" ? "Tệp vượt giới hạn hiển thị." : "Không xác minh được bản hiện tại."}</p>
      : !file.added.length && !file.removed.length ? <p>Không còn thay đổi của phiên này.</p>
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

function LineSummary({ rows, loadGit }: { rows: SessionRow[]; loadGit: GitRead }) {
  const needsGit = rows.some((row) => !row.verified);
  const [files, setFiles] = useState<DiffFile[] | string>();
  useEffect(() => {
    if (!needsGit) return;
    let cancelled = false;
    loadGit().then(({ data }) => {
      if (cancelled) return;
      const complete = data.mode === "since_start" && !data.fallback_reason && !data.report.truncated && !data.report.redacted_lines;
      setFiles(complete ? data.report.files : "Không đủ dữ liệu so với mốc đầu");
    }).catch((error) => { if (!cancelled) setFiles(failureReason(error)); });
    return () => { cancelled = true; };
  }, [loadGit, needsGit]);
  const totals = fileTotals(rows, Array.isArray(files) ? files : []);
  return <div className="ws-source-totals" role="group" aria-label="Số dòng trong các tệp đang hiển thị">
    {rows.some(row => row.verified) && <SourceTotal label="Đã xác minh" counts={totals.verified} reason="Có tệp chưa xác minh được" />}
    {needsGit && <SourceTotal label="Git · chưa rõ tác giả" counts={totals.git}
      reason={files === undefined ? "Đang đọc Git…" : typeof files === "string" ? files : "Thiếu tệp trong bản so sánh Git"} />}
  </div>;
}

function SourceTotal({ label, counts, reason }: { label: string; counts?: { added: number; removed: number }; reason?: string }) {
  return <div>
    <span>{label}</span>
    {counts ? <span className="rv-counts">
      <i className="rv-added">+{counts.added}</i>
      <i className="rv-deleted">−{counts.removed}</i>
    </span> : <span>{reason ?? "Chưa đủ dữ liệu"}</span>}
  </div>;
}
