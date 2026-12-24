import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import type { WorktreeChoice } from "../core";
import { count } from "../format";
import {
  BranchIcon,
  Button,
  CheckIcon,
  ChevronDownIcon,
  CodeView,
  CommentIcon,
  CopyIcon,
  DiffView,
  EmptyState,
  IconButton,
  InlineIcon,
  MenuButton,
  OpenFileIcon,
  Pane,
  RefreshIcon,
  SendIcon,
  SplitIcon,
  SplitPane,
} from "../kit";
import type { DiffMode, MenuItem, SplitLayout } from "../kit";
import { anchorOf, placeOf, quoteOf, requestText } from "../review";
import type { LineRange, ReviewComment, SendReviewRequest } from "../review";
import { FailureNotice } from "./FailureNotice";
import { CommentCard, DraftCard, RemovedCard } from "./ReviewComments";
import { LineCounts, ReviewFiles, StatusLetter } from "./ReviewFiles";
import { toReviewFile } from "./reviewFile";
import type { ReviewFile } from "./reviewFile";
import { useFile } from "./useFile";
import { useDiff, useWorktrees } from "./useReview";
import { removeComment, restoreComment, saveDraft } from "./useReviewNotes";
import type { ReviewSession } from "./useReviewNotes";
import { useStepKeys } from "./useStepKeys";

const DIFF_LABELS = { comment: "Thêm nhận xét", redacted: "đã che", redactedReason: "Giống bí mật" };
const NO_CARDS = new Map<number, ReactNode>();
const DELIVERED_MS = 2000;

interface Selection {
  path: string;
  anchor: number;
  head: number;
  byHand: boolean;
}

const rangeOf = ({ anchor, head }: Selection): LineRange => ({ first: Math.min(anchor, head), last: Math.max(anchor, head) });
const branchName = (choice: WorktreeChoice) => choice.branch ?? "HEAD tách rời";

function firstChoice(worktrees: WorktreeChoice[]): string | undefined {
  const open = worktrees.filter((item) => item.id !== null);
  const linked = open.filter((item) => item.branch !== item.base_branch);
  const wanted = open.find((item) => item.id === ".") ?? linked.find((item) => item.changed + item.untracked > 0) ?? linked[0] ?? open[0];
  return wanted?.id ?? undefined;
}

interface ReviewPageProps {
  session: ReviewSession;
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  split: SplitLayout;
  onSplit: (layout: SplitLayout) => void;
  onSend?: SendReviewRequest;
}

export function ReviewPage({ session, mode, onMode, split, onSplit, onSend }: ReviewPageProps) {
  const list = useWorktrees();
  const choices = list.data?.worktrees ?? [];
  const unreadable = list.data?.unreadable ?? [];
  const kept = choices.some((item) => item.id !== null && item.id === session.worktree) ? session.worktree : undefined;
  const worktree = kept ?? firstChoice(choices);
  const choice = choices.find((item) => item.id !== null && item.id === worktree);
  const diff = useDiff(worktree);
  const report = diff.data;

  const files = useMemo(() => (report?.files ?? []).map(toReviewFile), [report]);
  const changes = useMemo(() => files.flatMap(({ blocks }, at) => blocks.map((block) => ({ ...block, at }))), [files]);
  const [selection, setSelection] = useState<Selection>();
  const [folded, setFolded] = useState<Set<string>>(new Set());
  const [opened, setOpened] = useState<string>();
  const [delivery, setDelivery] = useState<{ done?: "copied" | "sent"; problem?: string }>({});
  const stack = useRef<HTMLDivElement>(null);
  const fresh = useRef(true);

  const notes = session.notesOf(worktree ?? "");
  const update = (change: Parameters<ReviewSession["update"]>[1]) => session.update(worktree ?? "", change);
  const { comments, draft, removed } = notes;

  const at = files.findIndex((item) => item.file.path === selection?.path);
  const active = files[at];
  const range = selection && rangeOf(selection);

  useEffect(() => {
    fresh.current = true;
    setFolded(new Set());
    setOpened(undefined);
    setSelection(undefined);
  }, [worktree]);

  useEffect(() => {
    if (files.length === 0) return;
    setSelection((previous) => {
      const file = files.find((item) => item.file.path === previous?.path) ?? files[0]!;
      const block = file.blocks[0];
      return { path: file.file.path, anchor: block?.last ?? 0, head: block?.first ?? 0, byHand: false };
    });
  }, [files]);

  useLayoutEffect(() => {
    if (!selection || opened) return;
    if (fresh.current) fresh.current = false;
    else stack.current?.querySelector("[data-head]")?.scrollIntoView({ block: "nearest" });
  }, [selection, mode, split.flipped, opened]);

  useEffect(() => {
    if (!delivery.done) return;
    const timer = window.setTimeout(() => setDelivery({}), DELIVERED_MS);
    return () => clearTimeout(timer);
  }, [delivery]);

  const unfold = (path: string) => setFolded((paths) => (paths.has(path) ? new Set([...paths].filter((item) => item !== path)) : paths));
  const goTo = (file: ReviewFile, block: LineRange | undefined) => {
    unfold(file.file.path);
    setOpened(undefined);
    setSelection({ path: file.file.path, anchor: block?.last ?? 0, head: block?.first ?? 0, byHand: false });
  };
  const openFile = (path: string) => {
    const file = files.find((item) => item.file.path === path);
    if (!file) return;
    goTo(file, file.blocks[0]);
    requestAnimationFrame(() => {
      stack.current?.focus({ preventScroll: true });
      stack.current?.querySelector(`[data-file="${files.indexOf(file)}"]`)?.scrollIntoView({ block: "start" });
    });
  };

  const position = changes.reduce((found, change, index) => (change.at < at || (change.at === at && range !== undefined && change.first <= range.first) ? index : found), -1);
  const step = (delta: number) => {
    if (changes.length === 0) return;
    const current = changes[position];
    const isOnChange = current?.at === at && current.first === range?.first;
    const next = delta > 0 ? position + 1 : isOnChange ? position - 1 : position;
    const change = changes[(next + changes.length) % changes.length]!;
    goTo(files[change.at]!, change);
  };
  useStepKeys(step);

  const pick = (file: ReviewFile, index: number, keepAnchor: boolean) =>
    setSelection((previous) => {
      const path = file.file.path;
      const canExtend = keepAnchor && previous?.path === path && file.rows[previous.anchor]?.hunk === file.rows[index]?.hunk;
      return { path, anchor: canExtend ? previous.anchor : index, head: index, byHand: true };
    });

  const comment = (file: ReviewFile, { first, last }: LineRange) => {
    if (file.lines.length === 0) return;
    const place = { path: file.file.path, ...placeOf(file.lines, first, last), quote: quoteOf(file.lines, first, last) };
    update((all) => {
      const isEditing = all.draft?.id !== undefined;
      return { ...(isEditing ? saveDraft(all) : all), draft: { ...place, note: isEditing ? "" : (all.draft?.note ?? "") } };
    });
  };
  const commentAt = (file: ReviewFile, index: number) => {
    const isInside = selection?.byHand && selection.path === file.file.path && range && index >= range.first && index <= range.last;
    if (!isInside) pick(file, index, false);
    comment(file, isInside ? range : { first: index, last: index });
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.target !== event.currentTarget || event.metaKey || event.ctrlKey || event.altKey) return;
    const delta = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (delta !== undefined && active && selection) {
      event.preventDefault();
      const next = selection.head + delta;
      if (!folded.has(selection.path) && active.rows[next]) {
        if (!event.shiftKey || active.rows[next].hunk === active.rows[selection.anchor]?.hunk) pick(active, next, event.shiftKey);
        return;
      }
      const readable = (item: ReviewFile) => item.rows.length > 0 && !folded.has(item.file.path);
      const other = delta > 0 ? files.slice(at + 1).find(readable) : files.slice(0, at).reverse().find(readable);
      if (other && !event.shiftKey) pick(other, delta > 0 ? 0 : other.rows.length - 1, false);
    } else if (event.key === "Enter" && active && range) {
      event.preventDefault();
      unfold(active.file.path);
      comment(active, range);
    }
  };

  const edit = (item: ReviewComment) => update((all) => ({ ...saveDraft(all), draft: item }));
  const remove = (item: ReviewComment) => update((all) => removeComment(all, item.id));
  const draftCard = draft && (
    <DraftCard
      key="draft"
      draft={draft}
      onNote={(note) => update((all) => (all.draft ? { ...all, draft: { ...all.draft, note } } : all))}
      onSave={() => {
        update(saveDraft);
        stack.current?.focus({ preventScroll: true });
      }}
      onDiscard={() => update((all) => ({ ...all, draft: undefined }))}
    />
  );
  const cards = new Map<string, Map<number, ReactNode[]>>();
  const loose: ReactNode[] = [];
  const place = (item: Omit<ReviewComment, "id">, card: (isStale: boolean) => ReactNode) => {
    const file = files.find((candidate) => candidate.file.path === item.path);
    const row = file && anchorOf({ ...item, id: 0 }, file.lines);
    if (row === undefined) return loose.push(card(true));
    const inFile = cards.get(item.path) ?? new Map<number, ReactNode[]>();
    inFile.set(row, [...(inFile.get(row) ?? []), card(false)]);
    cards.set(item.path, inFile);
  };
  if (report) {
    for (const item of comments) {
      if (item.id !== draft?.id) place(item, (isStale) => <CommentCard key={item.id} comment={item} isStale={isStale} onEdit={edit} onRemove={remove} />);
    }
    if (removed) place(removed, () => <RemovedCard key="removed" onRestore={() => update(restoreComment)} />);
    if (draft) place(draft, () => draftCard);
  }
  const cardsOf = (path: string) => {
    const found = cards.get(path);
    return found ? new Map([...found].map(([row, nodes]): [number, ReactNode] => [row, <div className="rv-inline">{nodes}</div>])) : NO_CARDS;
  };

  const base = report?.base_branch ?? choice?.base_branch ?? "main";
  const deliver = async (kind: "copied" | "sent") => {
    const request = { worktree: worktree ?? "", text: requestText({ branch: choice ? branchName(choice) : "", base, comments, files: report?.files ?? [] }) };
    try {
      await (kind === "copied" ? navigator.clipboard.writeText(request.text) : onSend?.(request));
      setDelivery({ done: kind });
    } catch (reason) {
      setDelivery({ problem: `${kind === "copied" ? "Chưa chép được" : "Chưa gửi được"}: ${reason instanceof Error ? reason.message : String(reason)}` });
    }
  };
  const reload = () => {
    list.reload();
    diff.reload();
  };

  if (list.failure) {
    return (
      <section className="overview app-start">
        <FailureNotice title="Chưa liệt kê được worktree" failure={list.failure}>
          <Button icon={<RefreshIcon />} onClick={list.reload}>
            Đọc lại
          </Button>
        </FailureNotice>
      </section>
    );
  }
  if (!list.data) return <section className="overview app-start" aria-busy="true" />;
  if (choices.length === 0 && unreadable.length === 0) {
    return (
      <section className="overview app-start">
        <EmptyState title="Không có repo git" />
        <Button icon={<RefreshIcon />} onClick={list.reload}>
          Đọc lại
        </Button>
      </section>
    );
  }

  const worktreeItems: MenuItem[] = [
    ...choices.map((item) => {
      const pending = item.changed + item.untracked;
      return {
        id: item.id ?? item.path,
        label: branchName(item),
        icon: <BranchIcon />,
        badge: item.id !== null && pending > 0 ? `${count(pending)} tệp` : undefined,
        tip: item.id === null ? `Ngoài thư mục đang mở hoặc đã bị xoá\n${item.path}` : item.path,
        needsAttention: item.id === null,
        disabled: item.id === null,
        checked: item === choice,
      };
    }),
    ...unreadable.map((repo) => ({ id: repo.path, label: repo.path.split("/").at(-1)!, icon: <BranchIcon />, tip: `${repo.reason}\n${repo.path}`, needsAttention: true, disabled: true, checked: false })),
  ];
  const total = (key: "added" | "removed") => files.reduce((sum, file) => sum + file[key], 0);

  return (
    <SplitPane
      layout={split}
      onLayoutChange={onSplit}
      separatorLabel="Độ rộng hai cột"
      primary={
        <Pane
          title="Thay đổi"
          swapLabel="Đảo hai cột"
          bar={
            <MenuButton label="So sánh" className="fl-scope rv-compare" tip={choice?.path} items={worktreeItems} onPick={session.onWorktree}>
              <BranchIcon />
              <b>{choice ? branchName(choice) : "Chọn worktree"}</b>
              {choice && <span>← {base}</span>}
              <ChevronDownIcon />
            </MenuButton>
          }
        >
          <div className="rv-summary">
            <span role="status">{report ? `${count(files.length)} tệp` : diff.isBusy ? "Đang đọc" : ""}</span>
            {report && <LineCounts added={total("added")} removed={total("removed")} />}
            {report?.truncated && <span className="cs-warn" data-tip="Tệp chưa hiện nằm trong Không hiện, tệp cuối có thể thiếu dòng">Đã cắt ở 1 MB</span>}
            <i />
            <IconButton label="Đọc lại" onClick={reload} disabled={diff.isBusy}>
              <RefreshIcon />
            </IconButton>
          </div>
          <ReviewFiles files={files} omitted={report?.omitted ?? []} current={selection?.path} notedCount={(path) => comments.filter((item) => item.path === path).length} onOpen={openFile} />
        </Pane>
      }
      secondary={
        <Pane
          title="Diff"
          swapLabel="Đảo hai cột"
          bar={
            <div className="rv-bar">
              {changes.length > 0 && (
                <>
                  <span role="status" aria-label={`Thay đổi ${position + 1} trong ${changes.length}`}>
                    {count(position + 1)}/{count(changes.length)}
                  </span>
                  <IconButton label="Thay đổi trước" shortcut="⇧⌘G" className="cs-prev" onClick={() => step(-1)}>
                    <ChevronDownIcon />
                  </IconButton>
                  <IconButton label="Thay đổi sau" shortcut="⌘G" onClick={() => step(1)}>
                    <ChevronDownIcon />
                  </IconButton>
                </>
              )}
              <i />
              {delivery.problem && <span className="cs-warn" role="alert">{delivery.problem}</span>}
              {comments.length > 0 && (
                <MenuButton
                  label={`Nhận xét ${comments.length}`}
                  className="fl-button fl-button-secondary"
                  align="end"
                  items={[
                    { id: "copied", label: "Chép yêu cầu", icon: <CopyIcon /> },
                    { id: "sent", label: "Gửi cho agent", icon: <SendIcon />, disabled: !onSend, tip: onSend ? undefined : "Worktree này chưa có agent" },
                  ]}
                  onPick={(id) => void deliver(id as "copied" | "sent")}
                >
                  {delivery.done ? <CheckIcon /> : <CommentIcon />}
                  <span aria-live="polite">{delivery.done === "copied" ? "Đã chép" : delivery.done === "sent" ? "Đã gửi" : `Nhận xét ${count(comments.length)}`}</span>
                  <ChevronDownIcon />
                </MenuButton>
              )}
              <IconButton label={mode === "inline" ? "Xem hai bên" : "Xem một cột"} onClick={() => onMode(mode === "inline" ? "split" : "inline")}>
                {mode === "inline" ? <SplitIcon /> : <InlineIcon />}
              </IconButton>
            </div>
          }
        >
          {diff.failure && (
            <FailureNotice title="Chưa đọc được diff" failure={diff.failure}>
              <Button icon={<RefreshIcon />} onClick={reload}>
                Đọc lại
              </Button>
            </FailureNotice>
          )}
          {!worktree && <EmptyState title="Không có worktree trong thư mục này" />}
          {opened !== undefined && worktree !== undefined && <WholeFile worktree={worktree} path={opened} onClose={() => setOpened(undefined)} />}
          {report && files.length === 0 && loose.length === 0 && <EmptyState title="Không có thay đổi" />}
          {report && (files.length > 0 || loose.length > 0) && (
            <div ref={stack} className="fl-code rv-stack" role="region" aria-label="Diff" tabIndex={0} hidden={opened !== undefined} onKeyDown={onKeyDown}>
              <div className="rv-stack-body">
                {loose.length > 0 && <div className="rv-inline">{loose}</div>}
                {files.map((item, index) => {
                  const { file, rows, headers, added, removed: gone, redacted } = item;
                  const isFolded = folded.has(file.path);
                  return (
                    <section key={file.path} className="rv-section" data-file={index} aria-label={file.path}>
                      <header>
                        <button
                          type="button"
                          className="rv-fold"
                          aria-expanded={!isFolded}
                          onClick={() => (isFolded ? unfold(file.path) : setFolded(new Set([...folded, file.path])))}
                        >
                          <ChevronDownIcon />
                          <StatusLetter file={file} />
                          <span data-tip-overflow=""><bdi dir="ltr">{file.old_path ? `${file.old_path} → ${file.path}` : file.path}</bdi></span>
                        </button>
                        {redacted > 0 && <small>{count(redacted)} dòng đã che</small>}
                        <LineCounts added={added} removed={gone} />
                        {file.status !== "deleted" && (
                          <IconButton label="Mở tệp" onClick={() => setOpened(file.path)}>
                            <OpenFileIcon />
                          </IconButton>
                        )}
                      </header>
                      {!isFolded && rows.length > 0 && (
                        <DiffView
                          rows={rows}
                          headers={headers}
                          mode={mode}
                          labels={DIFF_LABELS}
                          span={selection?.path === file.path && range ? { ...range, head: selection.head } : undefined}
                          cards={cardsOf(file.path)}
                          onPick={(line, keepAnchor) => pick(item, line, keepAnchor)}
                          onComment={(line) => commentAt(item, line)}
                        />
                      )}
                    </section>
                  );
                })}
              </div>
            </div>
          )}
        </Pane>
      }
    />
  );
}

function WholeFile({ worktree, path, onClose }: { worktree: string; path: string; onClose: () => void }) {
  const { file, failure } = useFile(worktree === "." ? path : `${worktree}/${path}`, undefined);
  useEffect(() => {
    const onKey = (event: globalThis.KeyboardEvent) => event.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
  return (
    <>
      <div className="rv-opened">
        <IconButton label="Về diff" shortcut="Esc" className="rv-back" onClick={onClose} autoFocus>
          <ChevronDownIcon />
        </IconButton>
        <code data-tip-overflow="">{path}</code>
      </div>
      {failure && <FailureNotice title="Chưa mở được tệp" failure={failure} />}
      {file && <CodeView label={path} text={file.lines.join("\n")} startLine={1} redactedLabel={(first, last) => (first === last ? `Dòng ${first} đã che` : `Dòng ${first}-${last} đã che`)} />}
    </>
  );
}
