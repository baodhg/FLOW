import { useLayoutEffect, useRef } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { COMPARE_LABELS } from "../branchTrail";
import { isSubmodule } from "../diffKinds";
import { count } from "../format";
import {
  Button,
  ChevronDownIcon,
  CommentIcon,
  DiffView,
  EmptyState,
  FileIcon,
  IconButton,
  InlineIcon,
  OpenFileIcon,
  Pane,
  RefreshIcon,
  SegmentedControl,
  SplitIcon,
} from "../kit";
import type { DiffMode } from "../kit";
import { anchorOf } from "../review";
import type { ReviewComment } from "../review";
import { removeComment, restoreComment, saveDraft } from "../reviewNotes";
import { FailureNotice } from "./FailureNotice";
import { CommentCard, DraftCard, RemovedCard } from "./ReviewComments";
import { ReviewNotice, readinessOf, useReview } from "./ReviewContext";
import { ImageDiff } from "./ImageDiff";
import { omittedTip } from "../omitted";
import { LineCounts, OmittedMark, StatusLetter } from "./ReviewFiles";
import type { ReviewFile } from "./reviewFile";
import { foldsOf } from "./useExpansions";
import { useStepKeys } from "./useStepKeys";
import { labels, t } from "../language";

const DIFF_LABELS = labels({ comment: "addComment", redacted: "redacted", redactedReason: "mayContainSecrets" });
const NO_CARDS = new Map<number, ReactNode>();

interface DiffPanelProps {
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  onComments: () => void;
  onOpenFile: (path: string, line?: number) => void;
}

export function DiffPanel({ mode, onMode, onComments, onOpenFile }: DiffPanelProps) {
  const review = useReview();
  const { diff, report, worktree, files, images, hidden, changes, position, step, selection, range, at, active } = review;
  const { folded, fold, unfold, pick, comment, commentAt, update, stack, reload } = review;
  const { comments, draft, removed } = review.notes;
  const root = useRef<HTMLDivElement>(null);
  const shown = useRef<string>(undefined);
  useStepKeys(step, root);
  const isReady = readinessOf(review) === "ready";

  useLayoutEffect(() => {
    if (!selection) return;
    if (shown.current !== worktree && !selection.byHand && at === 0) {
      shown.current = worktree;
      return;
    }
    shown.current = worktree;
    const reveal = () => stack.current?.querySelector("[data-head]")?.scrollIntoView({ block: "nearest" });
    reveal();
    const frame = requestAnimationFrame(reveal);
    return () => cancelAnimationFrame(frame);
  }, [selection, mode]);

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

  return (
    <div ref={root} className="rv-panel rv-diff">
      <Pane
        title="Diff"
        bar={
          <div className="rv-bar">
            {changes.length > 0 && (
              <>
                <span role="status" aria-label={t("changePositionOfTotal", { position: position + 1, total: changes.length })}>
                  {count(position + 1)}/{count(changes.length)}
                </span>
                <IconButton label={t("previousChange")} shortcut="⇧⌘G" className="rv-prev" onClick={() => step(-1)}>
                  <ChevronDownIcon />
                </IconButton>
                <IconButton label={t("nextChange")} shortcut="⌘G" onClick={() => step(1)}>
                  <ChevronDownIcon />
                </IconButton>
              </>
            )}
            <SegmentedControl
              label={t("compareDiff")}
              options={review.modes.map(({ value, notes }) => ({ value, label: notes > 0 && value !== review.mode ? `${COMPARE_LABELS[value]} (${count(notes)})` : COMPARE_LABELS[value] }))}
              value={review.mode}
              onChange={review.onMode}
            />
            {review.isFallback && (
              <span className="rv-warn" data-tip={t("theStartingPointIsNoLonger")}>
                {t("fromMergeBase")}
              </span>
            )}
            {review.missing !== undefined && (
              <span className="rv-warn" role="status" data-tip={[review.missing, ...(report?.omitted ?? []).filter(({ path }) => path === review.missing).map(omittedTip)].join("\n")}>
                {t("fileIsNotInTheDiff", { file: review.missing.split("/").at(-1)! })}
              </span>
            )}
            <i />
            {comments.length > 0 && (
              <Button icon={<CommentIcon />} onClick={onComments}>
                {t("commentsCount", { count: count(comments.length) })}
              </Button>
            )}
            <IconButton label={mode === "inline" ? t("splitView") : t("unifiedView")} onClick={() => onMode(mode === "inline" ? "split" : "inline")}>
              {mode === "inline" ? <SplitIcon /> : <InlineIcon />}
            </IconButton>
          </div>
        }
      >
        {diff.failure && (
          <FailureNotice title={t("cannotReadTheDiff")} failure={diff.failure}>
            <Button icon={<RefreshIcon />} onClick={reload}>
              {t("reload")}
            </Button>
          </FailureNotice>
        )}
        {!isReady && (
          <div className="rv-notice" aria-busy={readinessOf(review) === "loading"}>
            <ReviewNotice />
          </div>
        )}
        {(review.expansions.problem ?? hidden.problem) && <p className="sd-notice" role="alert">{review.expansions.problem ?? hidden.problem}</p>}
        {isReady && !worktree && <EmptyState title={t("noWorktreesInThisFolder")} />}
        {report && files.length + images.length + hidden.waiting.length + loose.length === 0 && <EmptyState title={t("noChanges")} />}
        {report && files.length + images.length + hidden.waiting.length + loose.length > 0 && (
          <div ref={stack} className="fl-code rv-stack" role="region" aria-label="Diff" tabIndex={0} onKeyDown={onKeyDown}>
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
                        <FileIcon path={file.path} status={file.status} />
                        <span data-tip-overflow=""><bdi dir="ltr">{file.old_path ? `${file.old_path} → ${file.path}` : file.path}</bdi></span>
                      </button>
                      {redacted > 0 && <small>{t("countRedactedLines", { count: count(redacted) })}</small>}
                      <LineCounts added={added} removed={gone} />
                      {file.status !== "deleted" && !isSubmodule(file) && !hidden.has(file.path) && review.branch === undefined && (
                        <IconButton label={t("openFile")} onClick={() => onOpenFile(file.path, file.hunks[0]?.lines.find((line) => line.new_line !== null)?.new_line ?? undefined)}>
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
                        folds={foldsOf(item, review.branch === undefined ? { kind: "worktree" } : { kind: "branch", branch: review.branch }, review.expansions)}
                        span={selection?.path === file.path && range ? { ...range, head: selection.head } : undefined}
                        cards={cardsOf(file.path)}
                        onPick={(line, keepAnchor) => pick(item, line, keepAnchor)}
                        onComment={(line) => commentAt(item, line)}
                      />
                    )}
                  </section>
                );
              })}
              {worktree && images.map((item, index) => (
                <section key={item.path} className="rv-section" data-image={index} aria-label={item.path}>
                  <header>
                    <button type="button" className="rv-fold" aria-expanded={!folded.has(item.path)} onClick={() => (folded.has(item.path) ? unfold(item.path) : fold(item.path))}>
                      <ChevronDownIcon />
                      <FileIcon path={item.path} status={item.status} />
                      <span data-tip-overflow=""><bdi dir="ltr">{item.path}</bdi></span>
                    </button>
                    <OmittedMark item={item} />
                  </header>
                  {!folded.has(item.path) && <ImageDiff worktree={worktree} path={item.path} before={{ kind: "commit", commit: report.merge_base }} after={review.branch === undefined ? { kind: "worktree" } : { kind: "branch", branch: review.branch }} isSplit={mode === "split"} version={report} />}
                </section>
              ))}
              {hidden.waiting.map((item, index) => (
                <section key={item.path} className="rv-section" data-hidden={index} aria-label={item.path}>
                  <header>
                    <button type="button" className="rv-fold" aria-expanded={false} aria-busy={hidden.isLoading(item.path)} data-tip={omittedTip(item)} onClick={() => review.openFile(item.path)}>
                      <ChevronDownIcon />
                      <FileIcon path={item.path} status={item.status} />
                      <span data-tip-overflow=""><bdi dir="ltr">{item.path}</bdi></span>
                    </button>
                    <OmittedMark item={item} />
                  </header>
                </section>
              ))}
            </div>
          </div>
        )}
      </Pane>
    </div>
  );
}

