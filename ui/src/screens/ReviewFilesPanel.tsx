import { useRef, useState } from "react";
import type { BranchGroups } from "../branchTrail";
import { count } from "../format";
import { BranchIcon, ChevronDownIcon, IconButton, MenuButton, Pane, RefreshIcon } from "../kit";
import type { MenuItem } from "../kit";
import { ReviewNotice, branchName, readinessOf, useReview } from "./ReviewContext";
import { GitButton } from "./GitDialog";
import type { ChangeView, GitGoal } from "./GitDialog";
import { GitHead } from "./GitHead";
import type { Tool } from "./GitHead";
import { LocalChanges } from "./LocalChanges";
import { LineCounts, ReviewFiles, truncatedTip } from "./ReviewFiles";
import { useLocalChanges } from "./useLocalChanges";
import { rereadPull } from "./usePullWatch";
import { useStepKeys } from "./useStepKeys";
import { t } from "../language";

export function ReviewFilesPanel({ branches, onBranch, onGit, hasGitButton, view }: { branches: BranchGroups; onBranch: (name: string) => void; onGit: (goal: GitGoal) => void; hasGitButton: boolean; view: ChangeView }) {
  const review = useReview();
  const { diff, report, choices, unreadable, choice, base, files, selection, notes, step, reload } = review;
  const root = useRef<HTMLDivElement>(null);
  useStepKeys(step, root);
  const isReady = readinessOf(review) === "ready";

  const hasLocal = review.worktree !== undefined && review.branch === undefined && choice?.kind !== "folder";

  const worktreeItems: MenuItem[] = [
    ...choices.map((item) => {
      const pending = item.changed + item.untracked;
      return {
        id: item.id ?? item.path,
        label: branchName(item),
        icon: <BranchIcon />,
        badge: item.id !== null && pending > 0 ? t("countFiles", { count: count(pending) }) : undefined,
        tip: item.id === null ? t("outsideTheOpenFolderOrDeleted", { path: item.path }) : item.path,
        needsAttention: item.id === null,
        disabled: item.id === null,
        checked: item === choice,
      };
    }),
    ...unreadable.map((repo) => ({ id: repo.path, label: repo.path.split("/").at(-1)!, icon: <BranchIcon />, tip: `${repo.reason}\n${repo.path}`, needsAttention: true, disabled: true, checked: false })),
  ];
  const rereadAll = () => {
    reload();
    if (hasLocal) rereadPull(review.worktree!);
  };
  const total = (key: "added" | "removed") => files.reduce((sum, file) => sum + file[key], 0);

  return (
    <div ref={root} className="rv-panel">
      <Pane
        title={t("changes")}
        bar={<>
          <MenuButton label={t("compare")} className="fl-scope rv-compare" tip={choice?.path} items={worktreeItems} onPick={review.onWorktree}>
            <BranchIcon />
            <b>{review.title ?? t("chooseWorktree")}</b>
            {choice && <span data-tip-overflow="">← {base}</span>}
            <ChevronDownIcon />
          </MenuButton>
          {hasGitButton && hasLocal && <GitButton onOpen={() => onGit({ worktree: review.worktree! })} />}
          <IconButton label={t("reload")} onClick={rereadAll} disabled={diff.isBusy}><RefreshIcon /></IconButton>
        </>}
      >
        {isReady ? (
          <>
            {!hasLocal && <div className="rv-summary">
              <span role="status">{report ? t("countFiles", { count: count(files.length + review.images.length + review.hidden.waiting.length) }) : diff.isBusy ? t("readingHistoryDialog") : ""}</span>
              {report && <LineCounts added={total("added")} removed={total("removed")} />}
              {report?.truncated && <span className="rv-warn" data-tip={truncatedTip()}>{t("cutAt1Mb")}</span>}
            </div>}
            <ReviewFiles isTruncated={!!report?.truncated} lead={hasLocal && <WorkingChanges key={choice?.path} worktree={review.worktree!} path={choice?.path ?? review.worktree!} version={diff.data} view={view} onGit={onGit} onWritten={reload} />} base={base} branches={branches} branch={review.branch} onBranch={onBranch} files={files} omitted={report?.omitted ?? []} waiting={review.hidden.waiting} current={selection?.path} notedCount={(path) => notes.comments.filter((item) => item.path === path).length} onOpen={review.openFile} />
          </>
        ) : (
          <div className="rv-notice" aria-busy={readinessOf(review) === "loading"}>
            <ReviewNotice />
          </div>
        )}
      </Pane>
    </div>
  );
}

function WorkingChanges({ worktree, path, version, view, onGit, onWritten }: { worktree: string; path: string; version: unknown; view: ChangeView; onGit: (goal: GitGoal) => void; onWritten: () => void }) {
  const state = useLocalChanges(worktree, path, version, onWritten, view.modelServer);
  const [tool, setTool] = useState<Tool>();
  return <LocalChanges state={state} onOpen={(key) => onGit({ worktree, key })} places={view}>
    <GitHead state={state} path={path} onCompose={view.onCompose} agents={view.agents} mode={view.mode} onMode={view.onMode} tool={tool} onTool={setTool} onConflict={(key) => onGit({ worktree, scope: "conflicts", key })} />
  </LocalChanges>;
}
