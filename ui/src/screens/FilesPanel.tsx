import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { watchChanges } from "../changeWatch";
import { listFolder, readConflicts } from "../core";
import type { FolderListing } from "../core";
import { count } from "../format";
import { ChevronDownIcon, FileIcon, FolderIcon, IconButton, Pane, RefreshIcon, StatusIcon } from "../kit";
import { pathIn } from "../searchHits";
import { ConflictMark } from "./GitHead";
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
  const { report, choice } = useReview();
  const isGit = choice?.kind === "git";
  const conflicts = useAnswer(useMemo(() => (isGit ? () => readConflicts(worktree) : undefined), [isGit, worktree]));
  useEffect(() => (isGit ? watchChanges(worktree, conflicts.reload) : undefined), [isGit, worktree, conflicts.reload]);
  const changed = useMemo(() => changedPaths(report, conflicts.data?.files), [report, conflicts.data]);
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
      {conflicts.failure && (
        <p className="ws-problem" role="alert">
          <StatusIcon state="failed" />
          <span>{conflicts.failure.error.message}</span>
        </p>
      )}
      <div className="ws-files" role="tree" aria-label={t("files")}>
        <Folder key={`${worktree}:${version}`} worktree={worktree} path="" depth={0} open={open} toggle={toggle} changed={changed} current={current} goal={wanted} onOpen={onOpen} />
      </div>
    </Pane>
  );
}

export const TreeMark = ({ own }: { own: ChangedPath }) => (own.status === "conflict" ? <ConflictMark state={own.state} /> : <StatusLetter file={own} />);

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
        const held = is_folder ? changed.filter((change) => change.path.startsWith(`${inside}/`)) : [];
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
              data-changed={held.length > 0 || undefined}
              onClick={() => {
                if (skipped) return;
                if (is_folder) toggle(inside);
                else onOpen(pathIn(worktree, inside), false);
              }}
              onDoubleClick={() => !skipped && !is_folder && onOpen(pathIn(worktree, inside), true)}
            >
              {is_folder ? <ChevronDownIcon /> : <FileIcon path={name} status={own?.status} />}
              <span data-tip-overflow="">{name}</span>
              {own && <TreeMark own={own} />}
              {held.length > 0 && <i className="ws-dot" data-conflict={held.some(({ status }) => status === "conflict") || undefined} />}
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
