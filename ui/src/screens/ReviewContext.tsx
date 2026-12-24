import { createContext, useContext, useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import type { WorktreeChoice } from "../core";
import { Button, EmptyState, RefreshIcon } from "../kit";
import { changePosition, placeOf, quoteOf, stepChange } from "../review";
import type { LineRange } from "../review";
import { saveDraft } from "../reviewNotes";
import { FailureNotice } from "./FailureNotice";
import { toReviewFile } from "./reviewFile";
import type { ReviewFile } from "./reviewFile";
import { useDiff, useWorktrees } from "./useReview";
import type { ReviewSession } from "./useReviewNotes";

interface Selection {
  path: string;
  anchor: number;
  head: number;
  byHand: boolean;
}

const rangeOf = ({ anchor, head }: Selection): LineRange => ({ first: Math.min(anchor, head), last: Math.max(anchor, head) });
export const branchName = (choice: WorktreeChoice) => choice.branch ?? "HEAD tách rời";

function firstChoice(worktrees: WorktreeChoice[]): string | undefined {
  const open = worktrees.filter((item) => item.id !== null);
  const linked = open.filter((item) => item.branch !== item.base_branch);
  const wanted = open.find((item) => item.id === ".") ?? linked.find((item) => item.changed + item.untracked > 0) ?? linked[0] ?? open[0];
  return wanted?.id ?? undefined;
}

function useReviewState(session: ReviewSession) {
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
  const stack = useRef<HTMLDivElement>(null);

  const notes = session.notesOf(worktree ?? "");
  const update = (change: Parameters<ReviewSession["update"]>[1]) => session.update(worktree ?? "", change);

  const at = files.findIndex((item) => item.file.path === selection?.path);
  const active = files[at];
  const range = useMemo(() => selection && rangeOf(selection), [selection]);

  useEffect(() => {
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

  const here = range && { at, first: range.first };
  const step = (delta: number) => {
    const change = stepChange(changes, here, delta);
    if (change) goTo(files[change.at]!, change);
  };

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

  return {
    list,
    diff,
    report,
    choices,
    unreadable,
    worktree,
    choice,
    base: report?.base_branch ?? choice?.base_branch ?? "main",
    onWorktree: session.onWorktree,
    files,
    changes,
    position: changePosition(changes, here),
    step,
    selection,
    range,
    at,
    active,
    folded,
    fold: (path: string) => setFolded((paths) => new Set([...paths, path])),
    unfold,
    opened,
    setOpened,
    openFile,
    pick,
    comment,
    commentAt,
    notes,
    update,
    stack,
    reload: () => {
      list.reload();
      diff.reload();
    },
  };
}

type Review = ReturnType<typeof useReviewState>;
const ReviewContext = createContext<Review | null>(null);

export function ReviewProvider({ session, children }: { session: ReviewSession; children: ReactNode }) {
  return <ReviewContext.Provider value={useReviewState(session)}>{children}</ReviewContext.Provider>;
}

export function useReview(): Review {
  const review = useContext(ReviewContext);
  if (!review) throw new Error("useReview needs a ReviewProvider above it");
  return review;
}

export type ReviewReadiness = "failed" | "loading" | "empty" | "ready";

export function readinessOf({ list, choices, unreadable }: Review): ReviewReadiness {
  if (list.failure) return "failed";
  if (!list.data) return "loading";
  return choices.length === 0 && unreadable.length === 0 ? "empty" : "ready";
}

export function ReviewNotice() {
  const { list } = useReview();
  const retry = (
    <Button icon={<RefreshIcon />} onClick={list.reload}>
      Đọc lại
    </Button>
  );
  if (list.failure) {
    return (
      <FailureNotice title="Chưa liệt kê được worktree" failure={list.failure}>
        {retry}
      </FailureNotice>
    );
  }
  if (!list.data) return null;
  return (
    <>
      <EmptyState title="Không có repo git" />
      {retry}
    </>
  );
}
