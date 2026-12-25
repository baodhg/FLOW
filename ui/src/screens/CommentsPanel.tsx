import { useEffect, useState } from "react";
import { BranchIcon, Button, CheckIcon, CopyIcon, Pane, SendIcon, StatusIcon } from "../kit";
import { isStale, requestText } from "../review";
import type { SendReviewRequest } from "../review";
import { removeComment, restoreComment, saveDraft } from "../reviewNotes";
import { CommentCard, RemovedCard } from "./ReviewComments";
import { branchName, useReview } from "./ReviewContext";

const DELIVERED_MS = 2000;

export function CommentsPanel({ agent, onSend, onShow }: { agent: string | undefined; onSend: SendReviewRequest | undefined; onShow: () => void }) {
  const { report, worktree, choice, base, notes, update, openFile } = useReview();
  const { comments, removed } = notes;
  const [done, setDone] = useState<"copied" | "sent">();
  const [problem, setProblem] = useState<string>();

  useEffect(() => {
    if (!done) return;
    const timer = window.setTimeout(() => setDone(undefined), DELIVERED_MS);
    return () => clearTimeout(timer);
  }, [done]);

  const deliver = async (kind: "copied" | "sent") => {
    const request = { worktree: worktree ?? "", text: requestText({ branch: choice ? branchName(choice) : "", base, comments, files: report?.files ?? [] }) };
    try {
      await (kind === "copied" ? navigator.clipboard.writeText(request.text) : onSend?.(request));
      setDone(kind);
      setProblem(undefined);
    } catch (reason) {
      const cause = reason instanceof Error ? reason.message : ((reason as { error?: { message?: string } })?.error?.message ?? String(reason));
      setProblem(`${kind === "copied" ? "Chưa chép được" : "Chưa gửi được"}: ${cause}`);
    }
  };
  const paths = [...new Set(comments.map(({ path }) => path))];

  return (
    <Pane
      title="Nhận xét"
      bar={
        <div className="ws-panel-bar">
          <BranchIcon />
          <b data-tip-overflow="">{choice ? branchName(choice) : "Nhận xét"}</b>
        </div>
      }
    >
      <div className="ws-comments">
        {removed && <RemovedCard onRestore={() => update(restoreComment)} />}
        {paths.map((path) => (
          <section key={path} aria-label={path}>
            <h3>
              <button type="button" onClick={() => {
                onShow();
                openFile(path);
              }}>
                <bdi data-tip-overflow="">{path}</bdi>
              </button>
            </h3>
            {comments
              .filter((comment) => comment.path === path)
              .map((comment) => (
                <CommentCard
                  key={comment.id}
                  comment={comment}
                  isStale={report !== undefined && isStale(comment, report.files)}
                  onEdit={(item) => {
                    onShow();
                    update((all) => ({ ...saveDraft(all), draft: item }));
                  }}
                  onRemove={(item) => update((all) => removeComment(all, item.id))}
                />
              ))}
          </section>
        ))}
        {comments.length === 0 && !removed && <p className="ws-none">Chưa có nhận xét</p>}
      </div>
      {problem && (
        <p className="ws-problem" role="alert">
          <StatusIcon state="failed" />
          <span>{problem}</span>
        </p>
      )}
      <footer className="ws-panel-foot" aria-live="polite">
        <Button icon={done === "copied" ? <CheckIcon /> : <CopyIcon />} disabled={comments.length === 0} onClick={() => void deliver("copied")}>
          {done === "copied" ? "Đã chép" : "Chép yêu cầu"}
        </Button>
        <span data-tip={onSend ? undefined : "Worktree này chưa có agent đang chạy"}>
          <Button icon={done === "sent" ? <CheckIcon /> : <SendIcon />} variant="primary" disabled={comments.length === 0 || !onSend} onClick={() => void deliver("sent")}>
            {done === "sent" ? "Đã gửi" : `Gửi cho ${agent ?? "agent"}`}
          </Button>
        </span>
      </footer>
    </Pane>
  );
}
