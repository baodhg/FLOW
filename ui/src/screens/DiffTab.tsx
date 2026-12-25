import { memo } from "react";
import type { DiffMode } from "../kit";
import { DiffPanel } from "./DiffPanel";
import { ReviewView } from "./ReviewContext";
import type { ReviewShelf } from "./ReviewContext";

interface DiffTabProps {
  shelf: ReviewShelf;
  worktree: string;
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  onComments: () => void;
  onOpenFile: (worktree: string, path: string, line?: number) => void;
}

export const DiffTab = memo(function DiffTab({ shelf, worktree, mode, onMode, onComments, onOpenFile }: DiffTabProps) {
  return (
    <ReviewView shelf={shelf} worktree={worktree}>
      <DiffPanel mode={mode} onMode={onMode} onComments={onComments} onOpenFile={(path, line) => onOpenFile(worktree, path, line)} />
    </ReviewView>
  );
});
