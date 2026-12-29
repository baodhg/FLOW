import { useState } from "react";
import type { MouseEvent, ReactNode } from "react";
import { fileMenu } from "../contextMenus";
import type { FileMenuInput } from "../contextMenus";
import { failureReason, revealFile } from "../core";
import { CommitIcon, ContextMenu, CopyIcon, DiffIcon, EyeOffIcon, FileIcon, FolderIcon, MinusIcon, OpenFileIcon, PlusIcon, TrashIcon, useContextMenu } from "../kit";

export interface FilePlaces {
  onOpenFile: (worktree: string, path: string, line?: number) => void;
  onOpenHead: (worktree: string, path: string) => void;
  onShowInFiles: (worktree: string, path: string) => void;
  onCopyPath: (worktree: string, path: string, isRelative: boolean) => void;
}

type OwnAction = "open-changes" | "discard" | "stage" | "unstage" | "ignore";

const ICONS: Record<string, ReactNode> = {
  "open-changes": <DiffIcon />,
  "open-file": <OpenFileIcon />,
  "open-head": <CommitIcon />,
  discard: <TrashIcon />,
  stage: <PlusIcon />,
  unstage: <MinusIcon />,
  ignore: <EyeOffIcon />,
  reveal: <FolderIcon />,
  "show-in-files": <FileIcon />,
  "copy-path": <CopyIcon />,
  "copy-relative": <CopyIcon />,
};

export function useFileMenu(worktree: string, places: FilePlaces, onLeave: () => void = () => {}) {
  const { menu, open, close } = useContextMenu();
  const [problem, setProblem] = useState<string>();
  const leaveTo = (go: () => void) => {
    onLeave();
    go();
  };
  const show = (event: MouseEvent, path: string, input: FileMenuInput, own: Record<OwnAction, () => void>) => {
    setProblem(undefined);
    open(event, path, fileMenu(input).map((item) => ({ ...item, icon: ICONS[item.id] })), (id) => {
      if (id === "open-file") leaveTo(() => places.onOpenFile(worktree, path));
      else if (id === "open-head") leaveTo(() => places.onOpenHead(worktree, input.headPath ?? path));
      else if (id === "show-in-files") leaveTo(() => places.onShowInFiles(worktree, path));
      else if (id === "reveal") revealFile(worktree, path).catch((error: unknown) => setProblem(failureReason(error)));
      else if (id === "copy-path" || id === "copy-relative") places.onCopyPath(worktree, path, id === "copy-relative");
      else own[id as OwnAction]();
    });
  };
  return { show, view: <>{menu && <ContextMenu menu={menu} onClose={close} />}{problem && <p className="lc-problem" role="alert">{problem}</p>}</> };
}
