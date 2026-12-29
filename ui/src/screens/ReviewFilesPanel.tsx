import { useRef, useState } from "react";
import type { BranchGroups } from "../branchTrail";
import { count } from "../format";
import { BranchIcon, ChevronDownIcon, IconButton, MenuButton, Pane, RefreshIcon } from "../kit";
import type { MenuItem } from "../kit";
import { ReviewNotice, branchName, readinessOf, useReview } from "./ReviewContext";
import { ChangeDialog } from "./ChangeDialog";
import type { ChangeView } from "./ChangeDialog";
import { LocalChanges } from "./LocalChanges";
import { LineCounts, ReviewFiles, TRUNCATED_TIP } from "./ReviewFiles";
import { useLocalChanges } from "./useLocalChanges";
import { useStepKeys } from "./useStepKeys";

export function ReviewFilesPanel({ branches, onBranch, view }: { branches: BranchGroups; onBranch: (name: string) => void; view: ChangeView }) {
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
        badge: item.id !== null && pending > 0 ? `${count(pending)} tệp` : undefined,
        tip: item.id === null ? `Ngoài thư mục đang mở hoặc đã bị xoá\n${item.path}` : item.path,
        needsAttention: item.id === null,
        disabled: item.id === null,
        checked: item === choice,
      };
    }),
    ...unreadable.map((repo) => ({ id: repo.path, label: repo.path.split("/").at(-1)!, icon: <BranchIcon />, tip: `${repo.reason}\n${repo.path}`, needsAttention: true, disabled: true, checked: false })),
  ];
  const total = (key: "added" | "removed") => files.reduce((sum, file) => sum + file[key], 0);

  return (
    <div ref={root} className="rv-panel">
      <Pane
        title="Thay đổi"
        bar={<>
          <MenuButton label="So sánh" className="fl-scope rv-compare" tip={choice?.path} items={worktreeItems} onPick={review.onWorktree}>
            <BranchIcon />
            <b>{review.title ?? "Chọn worktree"}</b>
            {choice && <span>← {base}</span>}
            <ChevronDownIcon />
          </MenuButton>
          <IconButton label="Đọc lại" onClick={reload} disabled={diff.isBusy}><RefreshIcon /></IconButton>
        </>}
      >
        {isReady ? (
          <>
            {!hasLocal && <div className="rv-summary">
              <span role="status">{report ? `${count(files.length + review.images.length + review.hidden.waiting.length)} tệp` : diff.isBusy ? "Đang đọc" : ""}</span>
              {report && <LineCounts added={total("added")} removed={total("removed")} />}
              {report?.truncated && <span className="rv-warn" data-tip={TRUNCATED_TIP}>Đã cắt ở 1 MB</span>}
            </div>}
            <ReviewFiles isTruncated={!!report?.truncated} lead={hasLocal && <WorkingChanges key={choice?.path} worktree={review.worktree!} path={choice?.path ?? review.worktree!} version={diff.data} view={view} onWritten={reload} />} base={base} branches={branches} branch={review.branch} onBranch={onBranch} files={files} omitted={report?.omitted ?? []} waiting={review.hidden.waiting} current={selection?.path} notedCount={(path) => notes.comments.filter((item) => item.path === path).length} onOpen={review.openFile} />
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

function WorkingChanges({ worktree, path, version, view, onWritten }: { worktree: string; path: string; version: unknown; view: ChangeView; onWritten: () => void }) {
  const state = useLocalChanges(worktree, path, version, onWritten, view.modelServer);
  const [opened, setOpened] = useState<string>();
  return <>
    <LocalChanges state={state} mode={view.mode} onMode={view.onMode} opened={opened} onOpen={setOpened} onOpenFile={(file) => view.onOpenFile(worktree, file)} />
    {opened && <ChangeDialog {...view} state={state} opened={opened} onOpen={setOpened} onClose={() => setOpened(undefined)} />}
  </>;
}
