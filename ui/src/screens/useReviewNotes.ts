import { useMemo, useState } from "react";
import type { Notes } from "../reviewNotes";

const NOTHING: Notes = { comments: [] };

export interface ReviewSession {
  notesOf: (worktree: string) => Notes;
  update: (worktree: string, change: (notes: Notes) => Notes) => void;
}

export function useReviewSession(folder: string | undefined): ReviewSession {
  const [notes, setNotes] = useState<Record<string, Notes>>({});
  return useMemo(() => {
    const root = folder ?? "";
    const keyOf = (worktree: string) => JSON.stringify([root, worktree]);
    return {
      notesOf: (worktree) => notes[keyOf(worktree)] ?? NOTHING,
      update: (worktree, change) => setNotes((all) => ({ ...all, [keyOf(worktree)]: change(all[keyOf(worktree)] ?? NOTHING) })),
    };
  }, [folder, notes]);
}
