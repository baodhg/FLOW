import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { count } from "../format";
import {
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
} from "../kit";
import type { DiffMode } from "../kit";
import { anchorOf, requestText } from "../review";
import type { ReviewComment, SendReviewRequest } from "../review";
import { removeComment, restoreComment, saveDraft } from "../reviewNotes";
import { FailureNotice } from "./FailureNotice";
import { CommentCard, DraftCard, RemovedCard } from "./ReviewComments";
import { ReviewNotice, branchName, readinessOf, useReview } from "./ReviewContext";
import { LineCounts, StatusLetter } from "./ReviewFiles";
import type { ReviewFile } from "./reviewFile";
import { useFile } from "./useFile";
import { useStepKeys } from "./useStepKeys";

const DIFF_LABELS = { comment: "Thêm nhận xét", redacted: "đã che", redactedReason: "Giống bí mật" };
const NO_CARDS = new Map<number, ReactNode>();
const DELIVERED_MS = 2000;

interface DiffPanelProps {
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  onSend?: SendReviewRequest;
}

export function DiffPanel({ mode, onMode, onSend }: DiffPanelProps) {
  const review = useReview();
  const { diff, report, worktree, choice, base, files, changes, position, step, selection, range, at, active } = review;
  const { folded, fold, unfold, opened, setOpened, pick, comment, commentAt, update, stack, reload } = review;
  const { comments, draft, removed } = review.notes;
  const [delivery, setDelivery] = useState<{ done?: "copied" | "sent"; problem?: string }>({});
  const root = useRef<HTMLDivElement>(null);
  const shown = useRef<string>(undefined);
  useStepKeys(step, root);
  const isReady = readinessOf(review) === "ready";

  useLayoutEffect(() => {
    if (!selection || opened) return;
    if (shown.current !== worktree && !selection.byHand && at === 0) {
      shown.current = worktree;
      return;
    }
    shown.current = worktree;
    const reveal = () => stack.current?.querySelector("[data-head]")?.scrollIntoView({ block: "nearest" });
    reveal();
    const frame = requestAnimationFrame(reveal);
    return () => cancelAnimationFrame(frame);
  }, [selection, mode, opened]);

  useEffect(() => {
    if (!delivery.done) return;
    const timer = window.setTimeout(() => setDelivery({}), DELIVERED_MS);
    return () => clearTimeout(timer);
  }, [delivery]);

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

  const deliver = async (kind: "copied" | "sent") => {
    const request = { worktree: worktree ?? "", text: requestText({ branch: choice ? branchName(choice) : "", base, comments, files: report?.files ?? [] }) };
    try {
      await (kind === "copied" ? navigator.clipboard.writeText(request.text) : onSend?.(request));
      setDelivery({ done: kind });
    } catch (reason) {
      setDelivery({ problem: `${kind === "copied" ? "Chưa chép được" : "Chưa gửi được"}: ${reason instanceof Error ? reason.message : String(reason)}` });
    }
  };

  return (
    <div ref={root} className="rv-panel">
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
                <IconButton label="Thay đổi trước" shortcut="⇧⌘G" className="rv-prev" onClick={() => step(-1)}>
                  <ChevronDownIcon />
                </IconButton>
                <IconButton label="Thay đổi sau" shortcut="⌘G" onClick={() => step(1)}>
                  <ChevronDownIcon />
                </IconButton>
              </>
            )}
            <i />
            {delivery.problem && <span className="rv-warn" role="alert">{delivery.problem}</span>}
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
        {!isReady && (
          <div className="rv-notice" aria-busy={readinessOf(review) === "loading"}>
            <ReviewNotice />
          </div>
        )}
        {isReady && !worktree && <EmptyState title="Không có worktree trong thư mục này" />}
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
                        onClick={() => (isFolded ? unfold(file.path) : fold(file.path))}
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
    </div>
  );
}

function WholeFile({ worktree, path, onClose }: { worktree: string; path: string; onClose: () => void }) {
  const { file, failure } = useFile(worktree === "." ? path : `${worktree}/${path}`, undefined);
  return (
    <div className="rv-whole" tabIndex={-1} onKeyDown={(event) => event.key === "Escape" && onClose()}>
      <div className="rv-opened">
        <IconButton label="Về diff" shortcut="Esc" className="rv-back" onClick={onClose} autoFocus>
          <ChevronDownIcon />
        </IconButton>
        <code data-tip-overflow="">{path}</code>
      </div>
      {failure && <FailureNotice title="Chưa mở được tệp" failure={failure} />}
      {file && <CodeView label={path} text={file.lines.join("\n")} startLine={1} redactedLabel={(first, last) => (first === last ? `Dòng ${first} đã che` : `Dòng ${first}-${last} đã che`)} />}
    </div>
  );
}
