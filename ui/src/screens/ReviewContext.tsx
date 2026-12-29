import { createContext, memo, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import type { ReactNode } from "react";
import { baseName, compareModes } from "../branchTrail";
import type { CompareMode, WorktreeChoice, WorktreeList } from "../core";
import { imagesOf } from "../diffKinds";
import { Button, RefreshIcon } from "../kit";
import { changePosition, placeOf, quoteOf, stepChange } from "../review";
import type { LineRange } from "../review";
import { saveDraft } from "../reviewNotes";
import { FailureNotice } from "./FailureNotice";
import { toReviewFile } from "./reviewFile";
import type { ReviewFile } from "./reviewFile";
import { useExpansions } from "./useExpansions";
import { useHiddenFiles } from "./useHiddenFiles";
import { useDiff } from "./useReview";
import type { Answer } from "./useReview";
import type { ReviewSession } from "./useReviewNotes";
import { t, useLanguage } from "../language";

function movedRows({ path, anchor, head }: Selection, before: ReviewFile[], after: ReviewFile[]): Pick<Selection, "anchor" | "head"> {
  const rowsIn = (files: ReviewFile[]) => files.find((item) => item.file.path === path)?.rows ?? [];
  const [old, now] = [rowsIn(before), rowsIn(after)];
  const move = (index: number) => {
    const row = old[index];
    return row === undefined ? 0 : Math.max(0, now.findIndex(({ oldNumber, newNumber }) => oldNumber === row.oldNumber && newNumber === row.newNumber));
  };
  return { anchor: move(anchor), head: move(head) };
}

export interface FileGoal {
  path: string;
}

interface Selection {
  path: string;
  anchor: number;
  head: number;
  byHand: boolean;
}

const rangeOf = ({ anchor, head }: Selection): LineRange => ({ first: Math.min(anchor, head), last: Math.max(anchor, head) });
export const branchName = (choice: WorktreeChoice) => choice.kind === "folder" ? choice.path.split("/").at(-1)! : choice.branch ?? t("detachedHead");

export function firstChoice(worktrees: WorktreeChoice[]): string | undefined {
  const open = worktrees.filter((item) => item.id !== null);
  const linked = open.filter((item) => item.branch !== item.base_branch);
  const wanted = open.find((item) => item.id === ".") ?? linked.find((item) => item.changed + item.untracked > 0) ?? linked[0] ?? open[0];
  return wanted?.id ?? undefined;
}

export const reviewKey = (worktree: string, branch?: string): string => (branch === undefined ? worktree : JSON.stringify([worktree, branch]));
export const notesKey = (review: string, mode: CompareMode): string => JSON.stringify([review, mode]);
export const DEFAULT_MODE: CompareMode = "against_base";
export const usableMode = (wanted: CompareMode | undefined, hasStart: boolean, branch?: string): CompareMode => (wanted && compareModes(hasStart, branch).includes(wanted) ? wanted : DEFAULT_MODE);

interface ReviewInput {
  worktree: string | undefined;
  branch?: string;
  mode: CompareMode;
  hasStart: boolean;
  version: string;
  onMode: (key: string, mode: CompareMode) => void;
  goal?: FileGoal;
  onGoal: (worktree: string) => void;
  session: ReviewSession;
  list: Answer<WorktreeList>;
  onWorktree: (id: string) => void;
}

function useReviewState({ worktree, branch, mode, hasStart, version, onMode, goal, onGoal, session, list, onWorktree }: ReviewInput) {
  const choices = list.data?.worktrees ?? [];
  const unreadable = list.data?.unreadable ?? [];
  const choice = choices.find((item) => item.id !== null && item.id === worktree);
  const diff = useDiff(worktree, mode, branch, `${choice?.changed}:${choice?.untracked}:${version}`);
  const unread = diff.data?.report;
  const key = reviewKey(worktree ?? "", branch);
  const hidden = useHiddenFiles(worktree, unread, { before: unread ? { kind: "commit", commit: unread.merge_base } : null, after: branch === undefined ? { kind: "worktree" } : { kind: "branch", branch } }, notesKey(key, mode));
  const report = hidden.report;
  const expansions = useExpansions(worktree);
  const files = useMemo(() => (report?.files ?? []).map((file) => toReviewFile(file, expansions.of(file))), [report, expansions]);
  const images = useMemo(() => (report ? imagesOf(report) : []), [report]);
  const changes = useMemo(() => files.flatMap(({ blocks }, at) => blocks.map((block) => ({ ...block, at }))), [files]);
  const [selection, setSelection] = useState<Selection>();
  const [missing, setMissing] = useState<string>();
  const [folded, setFolded] = useState<Set<string>>(new Set());
  const stack = useRef<HTMLDivElement>(null);

  const notes = session.notesOf(notesKey(key, mode));
  const update = (change: Parameters<ReviewSession["update"]>[1]) => session.update(notesKey(key, mode), change);

  const at = files.findIndex((item) => item.file.path === selection?.path);
  const active = files[at];
  const range = useMemo(() => selection && rangeOf(selection), [selection]);

  useEffect(() => {
    setFolded(new Set());
    setSelection(undefined);
    setMissing(undefined);
  }, [worktree, branch, mode]);

  const drawn = useRef({ unread, files });
  useLayoutEffect(() => {
    const before = drawn.current;
    drawn.current = { unread, files };
    if (files.length === 0) return;
    setSelection((previous) => {
      if (previous && before.unread === unread) return { ...previous, ...movedRows(previous, before.files, files) };
      const file = files.find((item) => item.file.path === previous?.path) ?? files[0]!;
      const block = file.blocks[0];
      return { path: file.file.path, anchor: block?.last ?? 0, head: block?.first ?? 0, byHand: false };
    });
  }, [files]);

  const unfold = (path: string) => setFolded((paths) => (paths.has(path) ? new Set([...paths].filter((item) => item !== path)) : paths));
  const goTo = (file: ReviewFile, block: LineRange | undefined) => {
    unfold(file.file.path);
    setSelection({ path: file.file.path, anchor: block?.last ?? 0, head: block?.first ?? 0, byHand: false });
  };
  const awaited = useRef<string>(undefined);
  const openFile = (path: string) => {
    const file = files.find((item) => item.file.path === path);
    const waits = hidden.waiting.some((item) => item.path === path);
    awaited.current = waits ? path : undefined;
    if (file) goTo(file, file.blocks[0]);
    else if (waits) hidden.load(path);
    else if (images.some((item) => item.path === path)) unfold(path);
    else return;
    requestAnimationFrame(() => {
      stack.current?.focus({ preventScroll: true });
      const place = file ? `[data-file="${files.indexOf(file)}"]` : waits ? `[data-hidden="${hidden.waiting.findIndex((item) => item.path === path)}"]` : `[data-image="${images.findIndex((item) => item.path === path)}"]`;
      stack.current?.querySelector(place)?.scrollIntoView({ block: "start" });
    });
  };

  useEffect(() => {
    const path = awaited.current;
    if (path !== undefined && !hidden.waiting.some((item) => item.path === path)) openFile(path);
  }, [hidden.waiting]);

  const retried = useRef<FileGoal>(undefined);
  useEffect(() => {
    if (!goal || worktree === undefined) return;
    const settle = (absent?: string) => {
      setMissing(absent);
      onGoal(worktree);
    };
    if (diff.failure) return settle();
    if (!report || diff.isBusy) return;
    if (files.some((item) => item.file.path === goal.path) || [...images, ...hidden.waiting].some(({ path }) => path === goal.path)) {
      settle();
      return openFile(goal.path);
    }
    if (retried.current === goal) return settle(goal.path);
    retried.current = goal;
    if (hasStart && mode !== "since_start") onMode(key, "since_start");
    else diff.reload();
  }, [goal, files, diff.failure, diff.isBusy]);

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
    branch,
    title: branch ?? (choice && branchName(choice)),
    mode,
    modes: compareModes(hasStart, branch).map((value) => ({ value, notes: session.notesOf(notesKey(key, value)).comments.length })),
    onMode: (next: CompareMode) => onMode(key, next),
    isFallback: diff.data !== undefined && diff.data.fallback_reason !== null,
    base: diff.data ? baseName(diff.data) : (choice?.base_branch ?? "main"),
    onWorktree,
    files,
    images,
    hidden,
    expansions,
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
    openFile,
    missing: files.some((item) => item.file.path === missing) ? undefined : missing,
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

export class ReviewShelf {
  private readonly reviews = new Map<string, Review>();
  private readonly watchers = new Set<() => void>();

  put(key: string, review: Review | undefined) {
    if (review) this.reviews.set(key, review);
    else this.reviews.delete(key);
    for (const notify of this.watchers) notify();
  }

  get = (key: string) => this.reviews.get(key);

  watch = (notify: () => void) => {
    this.watchers.add(notify);
    return () => void this.watchers.delete(notify);
  };
}

const NO_WORKTREE = "";

export const ReviewKeeper = memo(function ReviewKeeper({ shelf, ...input }: ReviewInput & { shelf: ReviewShelf }) {
  useLanguage();
  const review = useReviewState(input);
  const name = reviewKey(input.worktree ?? NO_WORKTREE, input.branch);
  useLayoutEffect(() => shelf.put(name, review));
  useLayoutEffect(() => () => shelf.put(name, undefined), [shelf, name]);
  return null;
});

export function ReviewView({ shelf, worktree = NO_WORKTREE, branch, children }: { shelf: ReviewShelf; worktree?: string; branch?: string; children: ReactNode }) {
  const review = useSyncExternalStore(shelf.watch, () => shelf.get(reviewKey(worktree, branch)));
  return review && <ReviewContext.Provider value={review}>{children}</ReviewContext.Provider>;
}

export function useReview(): Review {
  const review = useContext(ReviewContext);
  if (!review) throw new Error("useReview needs a ReviewView above it");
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
      {t("reload")}
    </Button>
  );
  if (list.failure) {
    return (
      <FailureNotice title={t("cannotListWorktrees")} failure={list.failure}>
        {retry}
      </FailureNotice>
    );
  }
  if (!list.data) return null;
  return (
    <>
      <p className="ws-none">{t("noGitRepo")}</p>
      {retry}
    </>
  );
}
