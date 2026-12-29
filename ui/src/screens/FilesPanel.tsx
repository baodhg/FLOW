import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listFolder } from "../core";
import type { FolderListing } from "../core";
import { count } from "../format";
import { ChevronDownIcon, FileIcon, FolderIcon, IconButton, Pane, RefreshIcon, StatusIcon } from "../kit";
import { pathIn } from "../searchHits";
import { StatusLetter } from "./ReviewFiles";
import { changedPaths } from "./reviewFile";
import type { ChangedPath } from "./reviewFile";
import { useReview } from "./ReviewContext";
import { SKIP_LABELS } from "./skipLabels";
import { useAnswer } from "./useReview";
import { t } from "../language";

interface FilesPanelProps {
  worktree: string;
  title: string;
  current: string | undefined;
  goal?: TreeGoal;
  onOpen: (path: string, isPinned: boolean) => void;
}

export interface TreeGoal {
  worktree: string;
  path: string;
}

const foldersOf = (path: string) => path.split("/").slice(0, -1).map((_, index, parts) => parts.slice(0, index + 1).join("/"));

export function FilesPanel({ worktree, title, current, goal, onOpen }: FilesPanelProps) {
  const [open, setOpen] = useState<Set<string>>(new Set());
  const [version, setVersion] = useState(0);
  const { report } = useReview();
  const changed = useMemo(() => changedPaths(report), [report]);
  const wanted = goal?.worktree === worktree ? goal : undefined;
  useEffect(() => {
    if (wanted) setOpen((paths) => new Set([...paths, ...foldersOf(wanted.path)]));
  }, [wanted]);
  const toggle = (path: string) =>
    setOpen((paths) => {
      const next = new Set(paths);
      if (!next.delete(path)) next.add(path);
      return next;
    });
  return (
    <Pane
      title={t("files")}
      bar={
        <div className="ws-panel-bar">
          <FolderIcon />
          <b data-tip-overflow="">{title}</b>
          <IconButton label={t("reload")} onClick={() => setVersion(version + 1)}>
            <RefreshIcon />
          </IconButton>
        </div>
      }
    >
      <div className="ws-files" role="tree" aria-label={t("files")}>
        <Folder key={`${worktree}:${version}`} worktree={worktree} path="" depth={0} open={open} toggle={toggle} changed={changed} current={current} goal={wanted} onOpen={onOpen} />
      </div>
    </Pane>
  );
}

interface FolderProps {
  worktree: string;
  path: string;
  depth: number;
  open: Set<string>;
  toggle: (path: string) => void;
  changed: ChangedPath[];
  current: string | undefined;
  goal: TreeGoal | undefined;
  onOpen: (path: string, isPinned: boolean) => void;
}

function Folder({ worktree, path, depth, ...shared }: FolderProps) {
  const place = path === "" ? worktree : pathIn(worktree, path);
  const { data, failure } = useAnswer<FolderListing>(useCallback(() => listFolder(place), [place]));
  const { open, toggle, changed, current, goal, onOpen } = shared;
  const spot = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    spot.current?.scrollIntoView({ block: "center" });
    spot.current?.focus({ preventScroll: true });
  }, [goal, data]);
  const indent = { paddingLeft: 8 + depth * 14 };
  if (failure) {
    return (
      <p className="ws-problem" style={indent} role="alert">
        <StatusIcon state="failed" />
        <span>{failure.error.message}</span>
      </p>
    );
  }
  return (
    <>
      {data?.entries.map(({ name, is_folder, skipped }) => {
        const inside = path === "" ? name : `${path}/${name}`;
        const isOpen = open.has(inside);
        const own = changed.find((change) => change.path === inside);
        const holdsChange = is_folder && changed.some((change) => change.path.startsWith(`${inside}/`));
        const isGoal = goal?.path === inside || (skipped !== null && !!goal?.path.startsWith(`${inside}/`));
        const isCurrent = goal ? isGoal : pathIn(worktree, inside) === current;
        return (
          <div key={name} role="none">
            <button
              ref={isGoal ? spot : undefined}
              type="button"
              role="treeitem"
              className="ws-entry"
              style={indent}
              aria-expanded={is_folder && !skipped ? isOpen : undefined}
              aria-selected={isCurrent}
              aria-disabled={skipped !== null || undefined}
              data-tip={skipped ? (SKIP_LABELS[skipped] ?? skipped) : undefined}
              data-tip-side="left"
              data-folder={is_folder || undefined}
              data-changed={holdsChange || undefined}
              onClick={() => {
                if (skipped) return;
                if (is_folder) toggle(inside);
                else onOpen(pathIn(worktree, inside), false);
              }}
              onDoubleClick={() => !skipped && !is_folder && onOpen(pathIn(worktree, inside), true)}
            >
              {is_folder ? <ChevronDownIcon /> : <FileIcon path={name} status={own?.status} />}
              <span data-tip-overflow="">{name}</span>
              {own && <StatusLetter file={own} />}
              {holdsChange && <i className="ws-dot" />}
            </button>
            {is_folder && isOpen && !skipped && <Folder worktree={worktree} path={inside} depth={depth + 1} {...shared} />}
          </div>
        );
      })}
      {data && data.omitted > 0 && (
        <p className="ws-omitted" style={indent}>
          <span data-tip={t("inGitignoreOrASymlink")} data-tip-side="left">
            {t("countHidden", { count: count(data.omitted) })}
          </span>
        </p>
      )}
    </>
  );
}
