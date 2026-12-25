import type { CommentPlace, ReviewComment } from "./review";

export type Draft = Omit<ReviewComment, "id"> & { id?: number };

export interface Notes {
  comments: ReviewComment[];
  draft?: Draft;
  removed?: ReviewComment;
}

const byPlace = (one: CommentPlace, other: CommentPlace) => one.path.localeCompare(other.path) || one.first - other.first;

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
