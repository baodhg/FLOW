import { useEffect, useState } from "react";
import type { AgentRequest, ReviewProgress } from "../agentWorkflow";
import { BranchIcon, Button, CheckIcon, CopyIcon, Pane, SendIcon, StatusIcon } from "../kit";
import { isStale, requestText } from "../review";
import { removeComment, restoreComment, saveDraft } from "../reviewNotes";
import { CommentCard, RemovedCard } from "./ReviewComments";
import { useReview } from "./ReviewContext";

const DELIVERED_MS = 2000;

interface CommentsPanelProps {
  progress: ReviewProgress;
  onProgress: (progress: ReviewProgress) => void;
  onCompose: (request: AgentRequest) => void;
  onShow: () => void;
}

export function CommentsPanel({ progress, onProgress, onCompose, onShow }: CommentsPanelProps) {
  const { report, choice, title, base, notes, update, openFile, diff, branch, mode } = useReview();
  const { comments, removed } = notes;
  const [done, setDone] = useState<"copied">();
  const [problem, setProblem] = useState<string>();

  useEffect(() => {
    if (!done) return;
    const timer = window.setTimeout(() => setDone(undefined), DELIVERED_MS);
    return () => clearTimeout(timer);
  }, [done]);

  const text = () => requestText({ branch: title ?? "", base, comments, files: report?.files ?? [] });
  const deliver = async () => {
    try {
      await navigator.clipboard.writeText(text());
      setDone("copied");
      setProblem(undefined);
    } catch (reason) {
      const cause = reason instanceof Error ? reason.message : ((reason as { error?: { message?: string } })?.error?.message ?? String(reason));
      setProblem(`Chưa chép được: ${cause}`);
    }
  };
  const paths = [...new Set(comments.map(({ path }) => path))];
  const isWhole = branch === undefined && mode === "against_base";
  const canReview = !!report && !diff.isBusy && !diff.failure && progress.revision !== "null" && isWhole;

  return (
    <Pane
      title="Nhận xét"
      bar={
        <div className="ws-panel-bar">
          <BranchIcon />
          <b data-tip-overflow="">{title ?? "Nhận xét"}</b>
        </div>
      }
    >
      <section className="aw-review" aria-label="Trạng thái review">
        <b>Nghiệm thu diff</b>
        <label>Kết quả kiểm tra do bạn ghi nhận
          <select disabled={!canReview} value={isWhole ? progress.checks : "unknown"} onChange={(event) => onProgress({ ...progress, checks: event.target.value as ReviewProgress["checks"], approved: false })}>
            <option value="unknown">Chưa xác nhận</option><option value="passed">Đạt</option><option value="failed">Không đạt</option>
          </select>
        </label>
        <label>Lệnh và kết quả thực tế<textarea disabled={!canReview} rows={2} value={isWhole ? progress.evidence : ""} placeholder="Ví dụ: npm test — 120 ca đạt" onChange={(event) => onProgress({ ...progress, evidence: event.target.value, approved: false })} /></label>
        {progress.checks !== "unknown" && !progress.evidence.trim() && <small>Chưa ghi bằng chứng cho kết quả kiểm tra.</small>}
        <label className="aw-approval"><input type="checkbox" checked={isWhole && progress.approved} disabled={!canReview} onChange={(event) => onProgress({ ...progress, approved: event.target.checked })} />Tôi đã duyệt diff hiện tại</label>
        {!canReview && <small>Mở diff so với nhánh gốc và chờ đọc xong để duyệt.</small>}
        {progress.sentAt && <small>Đã gửi nhận xét lúc {new Date(progress.sentAt).toLocaleTimeString("vi-VN")}. Đọc lại diff sau khi agent sửa.</small>}
        <small>Agent hoàn tất không xác nhận test đạt. Trạng thái này chỉ giữ trong bộ nhớ, mất hiệu lực khi cây đổi.</small>
      </section>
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
        <Button icon={done === "copied" ? <CheckIcon /> : <CopyIcon />} disabled={comments.length === 0} onClick={() => void deliver()}>
          {done === "copied" ? "Đã chép" : "Chép yêu cầu"}
        </Button>
        <span>
          <Button icon={<SendIcon />} variant="primary" disabled={comments.length === 0 || !choice || !report || diff.isBusy || !!diff.failure} onClick={() => choice && onCompose({
            worktree: choice.path,
            instruction: text(),
            attachments: [],
            onSent: () => onProgress({ ...progress, approved: false, checks: "unknown", evidence: "", sentAt: Date.now() }),
          })}>
            Xem trước và gửi
          </Button>
        </span>
      </footer>
    </Pane>
  );
}
