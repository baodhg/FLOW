import { useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, ReactNode } from "react";
import { failureReason, readDiff, readFileDiff, readSessionDiff } from "../core";
import type { DiffFile, LabeledDiff, SessionDiff } from "../core";
import type { AgentRequest } from "../agentWorkflow";
import { baseName } from "../branchTrail";
import { authorsOf, blocksOf, journalRows } from "../diffAuthors";
import type { AuthoredFile } from "../diffAuthors";
import { isLoadable, unreadTip, withLoaded } from "../omitted";
import { isImage, isSubmodule } from "../diffKinds";
import { count } from "../format";
import { AgentBrandIcon, BranchIcon, Button, CheckIcon, ChevronDownIcon, CloseIcon, CommitIcon, DiffView, IconButton, InlineIcon, MinusIcon, OpenFileIcon, PlusIcon, SendIcon, SplitIcon, TrashIcon } from "../kit";
import type { DiffMode, DiffOwner } from "../kit";
import { detailStatus, guessOf, watchVisibleDiff } from "../sessionDiff";
import type { DiffSource, Peer, SessionRow } from "../sessionDiff";
import type { ReviewComment } from "../review";
import { anchorOf, placeOf, quoteOf, requestText } from "../review";
import { removeComment, restoreComment, saveDraft } from "../reviewNotes";
import { ImageDiff } from "./ImageDiff";
import { CommentCard, DraftCard, RemovedCard } from "./ReviewComments";
import { notesKey, reviewKey } from "./ReviewContext";
import type { RowTools } from "./SessionChanges";
import type { FilePlaces } from "./useFileMenu";
import type { ReviewSession } from "./useReviewNotes";
import { LineCounts, PathName, StatusLetter } from "./ReviewFiles";
import { toReviewFile } from "./reviewFile";
import { foldsOf, useExpansions } from "./useExpansions";

const LABELS = { comment: "Thêm nhận xét", redacted: "đã che", redactedReason: "Có thể chứa secret" };
const NO_CARDS = new Map<number, ReactNode>();
const UNKNOWN = "Chưa rõ tác giả";
const problemText = (problem: string | null) => problem === "Limit" ? "Tệp vượt giới hạn hiển thị" : "Không xác minh được bản hiện tại";

export interface DiffEntry {
  key: string;
  row: SessionRow;
  branch?: string;
}

interface Reading {
  file?: DiffFile;
  authors: AuthoredFile[];
  notice?: string;
  image?: { base: string };
  isFallback: boolean;
  isHidden?: boolean;
}

export interface DialogView extends FilePlaces {
  modelServer: string;
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  notes: ReviewSession;
  onCompose: (request: AgentRequest) => void;
  seen: Record<string, string | undefined>;
  onSeen: (key: string, mark: string | undefined) => void;
}

interface Props extends Omit<DialogView, "seen" | "onSeen" | "modelServer"> {
  toolsOf: (row: SessionRow, branch: string | undefined) => RowTools;
  commitLabel: string;
  onCommit: () => void;
  isSeen: (key: string, row: SessionRow) => boolean;
  onSeen: (key: string, row: SessionRow) => void;
  source: DiffSource;
  entries: DiffEntry[];
  opened: string;
  onOpen: (key: string) => void;
  onClose: () => void;
  loadGit: () => ReturnType<typeof readDiff>;
  children: ReactNode;
}

const authored = (id: number, diff: SessionDiff, path: string, branch?: string): AuthoredFile[] => {
  const files = branch === undefined ? diff.files : diff.elsewhere.find((entry) => entry.branch === branch)?.files;
  const file = files?.find((entry) => entry.path === path);
  return file ? [{ id, added: file.added, removed: file.removed }] : [];
};

async function readFile(source: DiffSource, { row, branch }: DiffEntry, loadGit: Props["loadGit"]): Promise<{ value: Reading; diff?: LabeledDiff }> {
  const { path } = row;
  const peers = source.peers.filter(({ id, isTracked }) => isTracked && id !== source.id);
  const own = row.verified ? [{ id: source.id, added: row.verified.added, removed: row.verified.removed }] : [];
  const [git, ...found] = await Promise.all([
    (branch === undefined ? loadGit() : readDiff(source.worktree, "since_start", branch)).catch(failureReason),
    ...peers.map(({ id }) => readSessionDiff(id, source.worktree).then((diff) => authored(id, diff, path, branch), () => [])),
  ]);
  const authors = [...own, ...found.flat()];
  if (typeof git === "string") return { value: { authors, notice: git, isFallback: false } };
  const { mode, fallback_reason } = git.data;
  let { report } = git.data;
  const isHidden = report.omitted.some((entry) => entry.path === path && isLoadable(entry));
  if (isHidden) {
    const after = branch === undefined ? { kind: "worktree" as const } : { kind: "branch" as const, branch };
    const read = await readFileDiff(source.worktree, path, { kind: "commit", commit: report.merge_base }, after);
    report = withLoaded(report, new Map([[path, read.data]]));
  }
  const file = report.files.find((entry) => entry.path === path);
  const reason = report.omitted.find((entry) => entry.path === path)?.reason;
  const image = isImage({ path, reason }) ? { base: report.merge_base } : undefined;
  const notice = file || image ? undefined : reason ? unreadTip({ path, reason }) : report.truncated ? "Diff quá giới hạn" : "Git không có thay đổi ở tệp này";
  return { value: { file, authors, notice, image, isHidden, isFallback: mode !== "since_start" || fallback_reason !== null }, diff: { ...git.data, report } };
}

export function SessionDiffDialog({ source, entries, opened, onOpen, onClose, loadGit, mode, onMode, onOpenFile, notes: session, onCompose, commitLabel, onCommit, isSeen, onSeen, toolsOf, children }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const landing = useRef<"first" | "last">("first");
  const [reading, setReading] = useState<{ key: string; value: Reading }>();
  const [picked, setPicked] = useState<{ key: string; id: number | undefined }>();
  const [position, setPosition] = useState(0);
  const [selection, setSelection] = useState<{ anchor: number; head: number }>();
  const whole = useRef<{ key: string; diff?: LabeledDiff }>(undefined);
  const at = entries.findIndex(({ key }) => key === opened);
  const entry = entries[at];
  const latest = useRef(entry);
  latest.current = entry;
  const verified = JSON.stringify(entry?.row.verified);

  useEffect(() => {
    const element = dialog.current!;
    element.showModal();
    element.querySelector<HTMLElement>(".rv-file[aria-current] > button")?.focus();
    return () => element.close();
  }, []);
  useEffect(() => {
    if (!latest.current) return;
    return watchVisibleDiff(
      () => !document.hidden,
      () => readFile(source, latest.current!, loadGit),
      ({ value, diff }) => {
        whole.current = { key: opened, diff };
        setReading((before) => (before?.key === opened && JSON.stringify(before.value) === JSON.stringify(value) ? before : { key: opened, value }));
      },
      (error) => setReading({ key: opened, value: { authors: [], notice: failureReason(error), isFallback: false } }),
    );
  }, [opened, loadGit, source.id, source.worktree, verified]);

  const current = reading?.key === opened ? reading.value : undefined;
  const expansions = useExpansions(source.worktree);
  const shown = useMemo(() => {
    if (!current) return;
    const review = current.file && toReviewFile(current.file, expansions.of(current.file));
    const own = current.authors.find(({ id }) => id === source.id);
    const rows = review?.rows ?? (own ? journalRows(own) : []);
    return { review, lines: review?.lines ?? [], rows, headers: review?.headers ?? [], ...authorsOf(rows, current.authors) };
  }, [current, source.id, expansions]);
  const authors = shown ? [...shown.counts.keys()].sort((a, b) => (a === source.id ? -1 : b === source.id ? 1 : (a ?? Infinity) - (b ?? Infinity))) : [];
  const isShared = authors.length > 1;
  const focus = picked?.key === opened && shown?.counts.has(picked.id) ? picked.id : source.id;
  const isFocused = isShared && !!shown?.counts.has(focus);
  const blocks = useMemo(() => (shown ? blocksOf(shown.rows, (index) => !isFocused || shown.owners.get(index) === focus) : []), [shown, isFocused, focus]);
  const block = blocks[Math.min(position, blocks.length - 1)];
  const mark = block && `${shown!.rows[block.first]!.oldNumber}:${shown!.rows[block.first]!.newNumber}`;
  const peerOf = (id: number | undefined): Peer | undefined => source.peers.find((peer) => peer.id === id);
  const nameOf = (id: number | undefined) => (id === undefined ? UNKNOWN : `${peerOf(id)?.name ?? ""} #${id}`.trim());
  const toneOf = (id: number | undefined) => (id === undefined ? "var(--fl-muted)" : `var(--fl-tree-${(Math.max(0, source.peers.findIndex((peer) => peer.id === id)) % 6) + 1})`);
  const owners = useMemo(() => {
    if (!shown || !isShared) return;
    const marks = new Map<number, DiffOwner>();
    shown.rows.forEach(({ kind }, index) => {
      if (kind === "context") return;
      const id = shown.owners.get(index);
      const starts = index === 0 || shown.rows[index - 1]!.kind === "context" || shown.owners.get(index - 1) !== id;
      marks.set(index, { tone: toneOf(id), isMuted: isFocused && id !== focus, badge: starts ? <span className="sd-badge" aria-label={nameOf(id)} data-tip={nameOf(id)}>{id === undefined ? "?" : <><AgentBrandIcon family={peerOf(id)?.family} size={12} />#{id}</>}</span> : undefined });
    });
    return marks;
  }, [shown, isShared, isFocused, focus, source.peers]);

  useEffect(() => {
    if (!shown) return;
    setPosition(landing.current === "last" ? Math.max(0, blocks.length - 1) : 0);
    landing.current = "first";
  }, [reading?.key, focus]);
  useEffect(() => setSelection(undefined), [shown, position, focus]);
  useEffect(() => {
    if (block) stage.current?.querySelector("[data-head]")?.scrollIntoView({ block: "center" });
    else stage.current?.scrollTo({ top: 0 });
  }, [reading?.key, mark, mode]);

  const move = (delta: number) => {
    const next = entries[at + delta];
    if (next) onOpen(next.key);
    return !!next;
  };
  const step = (delta: number) => {
    const next = Math.min(position, blocks.length - 1) + delta;
    if (blocks[next]) return setPosition(next);
    landing.current = delta < 0 ? "last" : "first";
    if (!move(delta)) landing.current = "first";
  };
  const onKeyDown = (event: KeyboardEvent) => {
    event.stopPropagation();
    const isStep = (event.key.toLowerCase() === "g" && (event.metaKey || event.ctrlKey)) || event.key === "F4";
    if (isStep) {
      event.preventDefault();
      step(event.shiftKey ? -1 : 1);
      return;
    }
    if (event.key === "Enter" && event.target === stage.current && block) {
      event.preventDefault();
      comment(selection?.head ?? block.first, range ?? block);
      return;
    }
    const delta = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (delta === undefined || !(event.target as Element).closest(".sd-list")) return;
    event.preventDefault();
    if (move(delta)) requestAnimationFrame(() => dialog.current?.querySelector<HTMLElement>(".rv-file[aria-current] > button")?.focus());
  };

  const row = entry?.row;
  const place = notesKey(reviewKey(source.worktree, entry?.branch), "since_start");
  const notes = session.notesOf(place);
  const update = (change: Parameters<ReviewSession["update"]>[1]) => session.update(place, change);
  const range = selection && { first: Math.min(selection.anchor, selection.head), last: Math.max(selection.anchor, selection.head) };
  const canComment = !!row && !!shown?.lines.length;
  const pick = (index: number, keepAnchor: boolean) => {
    const keeps = keepAnchor && selection && shown?.rows[selection.anchor]?.hunk === shown?.rows[index]?.hunk;
    setSelection({ anchor: keeps ? selection.anchor : index, head: index });
  };
  const comment = (index: number, chosen = range) => {
    if (!row || !shown?.lines.length) return;
    const { first, last } = chosen && index >= chosen.first && index <= chosen.last ? chosen : { first: index, last: index };
    const target = { path: row.path, ...placeOf(shown.lines, first, last), quote: quoteOf(shown.lines, first, last) };
    update((all) => ({ ...(all.draft?.id === undefined ? all : saveDraft(all)), draft: { ...target, note: all.draft?.id === undefined ? (all.draft?.note ?? "") : "" } }));
  };
  const cards = new Map<number, ReactNode[]>();
  const loose: ReactNode[] = [];
  const attach = (item: Omit<ReviewComment, "id">, card: (isStale: boolean) => ReactNode) => {
    if (item.path !== row?.path || !shown) return;
    const at = anchorOf({ ...item, id: 0 }, shown.lines);
    if (at === undefined) loose.push(card(true));
    else cards.set(at, [...(cards.get(at) ?? []), card(false)]);
  };
  for (const item of notes.comments) {
    if (item.id !== notes.draft?.id) attach(item, (isStale) => <CommentCard key={item.id} comment={item} isStale={isStale} onEdit={(draft) => update((all) => ({ ...saveDraft(all), draft }))} onRemove={({ id }) => update((all) => removeComment(all, id))} />);
  }
  if (notes.removed) attach(notes.removed, () => <RemovedCard key="removed" onRestore={() => update(restoreComment)} />);
  if (notes.draft) attach(notes.draft, () => <DraftCard key="draft" draft={notes.draft!} onNote={(note) => update((all) => (all.draft ? { ...all, draft: { ...all.draft, note } } : all))}
    onSave={() => { update(saveDraft); stage.current?.focus({ preventScroll: true }); }} onDiscard={() => update((all) => ({ ...all, draft: undefined }))} />);
  const send = () => {
    const diff = whole.current?.key === opened ? whole.current.diff : undefined;
    if (!diff) return;
    onCompose({ worktree: source.path, recipient: source.id, attachments: [], instruction: requestText({ branch: entry?.branch ?? source.branch, base: baseName(diff), comments: notes.comments, files: diff.report.files }) });
  };
  const tools = row && toolsOf(row, entry.branch);
  const whose = tools?.input.owner ? ` của ${tools.input.owner}` : "";
  const hasSeen = !!row && isSeen(opened, row);
  const status = row && detailStatus(row.status, current?.file?.status);
  const guess = row && guessOf(row, source);
  const problem = row?.verified?.problem;
  const canOpen = row && !current?.isHidden && entry.branch === undefined && status?.status !== "deleted" && !isSubmodule(current?.file);
  const lineAt = block && shown?.rows.slice(block.first).find(({ newNumber }) => newNumber !== undefined)?.newNumber;
  const total = authors.reduce((sum, id) => ({ added: sum.added + shown!.counts.get(id)!.added, removed: sum.removed + shown!.counts.get(id)!.removed }), { added: 0, removed: 0 });
  return (
    <dialog ref={dialog} className="sd-dialog" aria-label={`Thay đổi của ${source.name} #${source.id}`} onCancel={(event) => { event.preventDefault(); onClose(); }} onKeyDown={onKeyDown}
      onClick={(event) => event.target === event.currentTarget && onClose()}>
      <div className="sd-frame">
        <header className="sd-head">
          <AgentBrandIcon family={peerOf(source.id)?.family} />
          <strong>{source.name} #{source.id}</strong>
          <span className="sd-branch" data-tip={source.path}><BranchIcon /><b>{entry?.branch ?? source.branch}</b></span>
          <i />
          {notes.comments.length > 0 && <Button icon={<SendIcon />} disabled={!current?.file} onClick={send}>Gửi {count(notes.comments.length)} nhận xét</Button>}
          <Button icon={<CommitIcon />} onClick={onCommit}>{commitLabel}</Button>
          {blocks.length > 0 && <span role="status" className="sd-position" aria-label={`Thay đổi ${Math.min(position, blocks.length - 1) + 1} trong ${blocks.length}`}>{count(Math.min(position, blocks.length - 1) + 1)}/{count(blocks.length)}</span>}
          <IconButton label="Thay đổi trước" shortcut="⇧⌘G" className="rv-prev" onClick={() => step(-1)}><ChevronDownIcon /></IconButton>
          <IconButton label="Thay đổi sau" shortcut="⌘G" onClick={() => step(1)}><ChevronDownIcon /></IconButton>
          <IconButton label={mode === "inline" ? "Xem hai bên" : "Xem một cột"} onClick={() => onMode(mode === "inline" ? "split" : "inline")}>{mode === "inline" ? <SplitIcon /> : <InlineIcon />}</IconButton>
          <IconButton label="Đóng" shortcut="Esc" onClick={onClose}><CloseIcon /></IconButton>
        </header>
        <nav className="sd-list ws-session-source" aria-label="Tệp của phiên">{children}</nav>
        <section className="sd-file" aria-label={row?.path ?? "Tệp"}>
          {row && status && <header>
            <StatusLetter file={{ status: status.status, old_path: current?.file?.old_path ?? null }} />
            <span className="sd-path"><PathName path={row.path} /></span>
            {guess && <span className="ws-guess" role="img" aria-label={guess} data-tip={guess} />}
            {problem && <span className="rv-warn" data-tip={problemText(problem)}>Chưa xác minh đủ</span>}
            {current?.isFallback && <span className="rv-warn" data-tip="Điểm xuất phát không còn là tổ tiên của HEAD">Từ merge-base</span>}
            <i />
            {isShared ? <span className="sd-authors" role="group" aria-label="Tác giả">{authors.map((id) =>
              <button key={id ?? "unknown"} type="button" aria-pressed={isFocused && id === focus} aria-label={nameOf(id)} data-tip={nameOf(id)} style={{ "--owner": toneOf(id) } as CSSProperties} onClick={() => { setPicked({ key: opened, id }); setPosition(0); }}>
                {id === undefined ? "?" : <><AgentBrandIcon family={peerOf(id)?.family} size={14} />#{id}</>}<LineCounts {...shown!.counts.get(id)!} />
              </button>)}</span> : <LineCounts {...total} />}
            {tools?.question || <>
              {tools?.input.canDiscard && <IconButton isDanger label={`Discard Changes${whose}`} disabled={tools.isBusy} onClick={tools.own.discard}><TrashIcon /></IconButton>}
              {tools?.input.canStage ? <Button icon={<PlusIcon />} aria-label={`Stage Changes${whose}`} disabled={tools.isBusy} onClick={tools.own.stage}>Stage{tools.input.owner ? ` phần của #${source.id}` : ""}</Button>
                : tools?.input.canUnstage && <Button icon={<MinusIcon />} disabled={tools.isBusy} onClick={tools.own.unstage}>Unstage</Button>}
            </>}
            <IconButton label={hasSeen ? "Bỏ đánh dấu đã xem" : "Đánh dấu đã xem"} aria-pressed={hasSeen} className="sd-seen" onClick={() => onSeen(opened, row)}><CheckIcon /></IconButton>
            {canOpen && <IconButton label="Mở tệp" onClick={() => { onClose(); onOpenFile(source.worktree, row.path, lineAt); }}><OpenFileIcon /></IconButton>}
          </header>}
          {current?.notice && <p className="sd-notice" role="status">{current.notice}</p>}
          {expansions.problem && <p className="sd-notice" role="alert">{expansions.problem}</p>}
          <div ref={stage} className="fl-code rv-stack sd-code" tabIndex={0} role="region" aria-label="Diff" aria-busy={!!entry && !current}>
            {loose.length > 0 && <div className="rv-inline">{loose}</div>}
            {!entry && <p className="sd-empty">Tệp không còn trong danh sách</p>}
            {row && current?.image && <ImageDiff worktree={source.worktree} path={row.path} before={{ kind: "commit", commit: current.image.base }} after={entry.branch === undefined ? { kind: "worktree" } : { kind: "branch", branch: entry.branch }} isSplit={mode === "split"} version={row.changed_at} />}
            {shown && shown.rows.length > 0 && <div className="sd-body"><DiffView rows={shown.rows} headers={shown.headers} mode={mode} labels={LABELS} owners={owners} folds={shown.review && foldsOf(shown.review, entry?.branch === undefined ? { kind: "worktree" } : { kind: "branch", branch: entry.branch }, expansions)} cards={cards.size ? new Map([...cards].map(([at, nodes]): [number, ReactNode] => [at, <div className="rv-inline">{nodes}</div>])) : NO_CARDS} onComment={canComment ? (index) => comment(index) : undefined}
              span={range ? { ...range, head: selection!.head } : block && { ...block, head: block.first }} onPick={pick} /></div>}
          </div>
        </section>
      </div>
    </dialog>
  );
}
