import { useMemo, useState } from "react";
import type { CommentPlace, ReviewComment } from "../review";

export type Draft = Omit<ReviewComment, "id"> & { id?: number };

interface Notes {
  comments: ReviewComment[];
  draft?: Draft;
  removed?: ReviewComment;
}

const NOTHING: Notes = { comments: [] };
const byPlace = (one: CommentPlace, other: CommentPlace) => one.path.localeCompare(other.path) || one.first - other.first;

export interface ReviewSession {
  worktree: string | undefined;
  onWorktree: (id: string) => void;
  notesOf: (worktree: string) => Notes;
  update: (worktree: string, change: (notes: Notes) => Notes) => void;
}

export function useReviewSession(folder: string | undefined): ReviewSession {
  const [chosen, setChosen] = useState<Record<string, string>>({});
  const [notes, setNotes] = useState<Record<string, Notes>>({});
  return useMemo(() => {
    const root = folder ?? "";
    const keyOf = (worktree: string) => JSON.stringify([root, worktree]);
    return {
      worktree: chosen[root],
      onWorktree: (id) => setChosen((all) => ({ ...all, [root]: id })),
      notesOf: (worktree) => notes[keyOf(worktree)] ?? NOTHING,
      update: (worktree, change) => setNotes((all) => ({ ...all, [keyOf(worktree)]: change(all[keyOf(worktree)] ?? NOTHING) })),
    };
  }, [folder, chosen, notes]);
}

export function saveDraft(notes: Notes): Notes {
  const { draft } = notes;
  if (!draft?.note.trim()) return notes;
  const id = draft.id ?? Math.max(0, ...notes.comments.map((comment) => comment.id), notes.removed?.id ?? 0) + 1;
  const others = notes.comments.filter((comment) => comment.id !== id);
  return { comments: [...others, { ...draft, id }].sort(byPlace) };
}

export const removeComment = (notes: Notes, id: number): Notes => ({
  ...notes,
  draft: notes.draft?.id === id ? undefined : notes.draft,
  comments: notes.comments.filter((comment) => comment.id !== id),
  removed: notes.comments.find((comment) => comment.id === id),
});

export const restoreComment = (notes: Notes): Notes =>
  notes.removed ? { ...notes, comments: [...notes.comments, notes.removed].sort(byPlace), removed: undefined } : notes;
