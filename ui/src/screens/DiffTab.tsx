import { memo } from "react";
import type { DiffMode } from "../kit";
import { DiffPanel } from "./DiffPanel";
import { ReviewView } from "./ReviewContext";
import type { ReviewShelf } from "./ReviewContext";
import { useLanguage } from "../language";

interface DiffTabProps {
  shelf: ReviewShelf;
  worktree: string;
  branch?: string;
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  onComments: () => void;
  onOpenFile: (worktree: string, path: string, line?: number) => void;
}

export const DiffTab = memo(function DiffTab({ shelf, worktree, branch, mode, onMode, onComments, onOpenFile }: DiffTabProps) {
  useLanguage();
  return (
    <ReviewView shelf={shelf} worktree={worktree} branch={branch}>
      <DiffPanel mode={mode} onMode={onMode} onComments={onComments} onOpenFile={(path, line) => onOpenFile(worktree, path, line)} />
    </ReviewView>
  );
});
