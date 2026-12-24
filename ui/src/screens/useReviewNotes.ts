import { useMemo, useState } from "react";
import type { Notes } from "../reviewNotes";

const NOTHING: Notes = { comments: [] };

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
