import { useRef } from "react";
import type { ListedBranch } from "../branchTrail";
import { count } from "../format";
import { BranchIcon, ChevronDownIcon, IconButton, MenuButton, Pane, RefreshIcon } from "../kit";
import type { MenuItem } from "../kit";
import { ReviewNotice, branchName, readinessOf, useReview } from "./ReviewContext";
import { LineCounts, ReviewFiles } from "./ReviewFiles";
import { useStepKeys } from "./useStepKeys";

export function ReviewFilesPanel({ branches, onBranch }: { branches: ListedBranch[]; onBranch: (name: string) => void }) {
  const review = useReview();
  const { diff, report, choices, unreadable, choice, base, files, selection, notes, step, reload } = review;
  const root = useRef<HTMLDivElement>(null);
  useStepKeys(step, root);
  const isReady = readinessOf(review) === "ready";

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
        bar={
          <MenuButton label="So sánh" className="fl-scope rv-compare" tip={choice?.path} items={worktreeItems} onPick={review.onWorktree}>
            <BranchIcon />
            <b>{review.title ?? "Chọn worktree"}</b>
            {choice && <span>← {base}</span>}
            <ChevronDownIcon />
          </MenuButton>
        }
      >
        {isReady ? (
          <>
            <div className="rv-summary">
              <span role="status">{report ? `${count(files.length)} tệp` : diff.isBusy ? "Đang đọc" : ""}</span>
              {report && <LineCounts added={total("added")} removed={total("removed")} />}
              {report?.truncated && <span className="rv-warn" data-tip="Tệp chưa hiện nằm trong Không hiện, tệp cuối có thể thiếu dòng">Đã cắt ở 1 MB</span>}
              <i />
              <IconButton label="Đọc lại" onClick={reload} disabled={diff.isBusy}>
                <RefreshIcon />
              </IconButton>
            </div>
            <ReviewFiles branches={branches} branch={review.branch} onBranch={onBranch} files={files} omitted={report?.omitted ?? []} current={selection?.path} notedCount={(path) => notes.comments.filter((item) => item.path === path).length} onOpen={review.openFile} />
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
