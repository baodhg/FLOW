import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import type { AgentRequest, ReviewProgress } from "../agentWorkflow";
import { exactTime, shortAge } from "../format";
import { BranchIcon, Button, CheckIcon, CopyIcon, Pane, SegmentedControl, SendIcon, StatusIcon, Switch } from "../kit";
import { isStale, requestText } from "../review";
import { removeComment, restoreComment, saveDraft } from "../reviewNotes";
import { CommentCard, RemovedCard } from "./ReviewComments";
import { useReview } from "./ReviewContext";
import { t } from "../language";

const DELIVERED_MS = 2000;
const CHECKS: { value: ReviewProgress["checks"]; label: string; icon: ReactNode }[] = [
  { value: "unknown", get label() { return t("unknown"); }, icon: <StatusIcon state="idle" /> },
  { value: "passed", get label() { return t("passed"); }, icon: <StatusIcon state="done" /> },
  { value: "failed", get label() { return t("failedCommentsPanel"); }, icon: <StatusIcon state="failed" /> },
];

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
      setProblem(t("cannotCopyCause", { cause }));
    }
  };
  const paths = [...new Set(comments.map(({ path }) => path))];
  const isWhole = branch === undefined && mode === "against_base";
  const canReview = !!report && !diff.isBusy && !diff.failure && progress.revision !== "null" && isWhole;
  const checks = isWhole ? progress.checks : "unknown";

  return (
    <Pane
      title={t("comments")}
      bar={
        <div className="ws-panel-bar">
          <BranchIcon />
          <b data-tip-overflow="">{title ?? t("comments")}</b>
        </div>
      }
    >
      <fieldset className="aw-review" aria-label={t("diffReview")} disabled={!canReview} data-tip={canReview ? undefined : t("needsAFullyReadDiffAgainst")} data-tip-side="left">
        <SegmentedControl label={t("checkResult")} value={checks} onChange={(value) => onProgress({ ...progress, checks: value, approved: false })} options={CHECKS} />
        <textarea aria-label={t("commandAndResult")} rows={2} value={isWhole ? progress.evidence : ""} placeholder="npm test: 120 passed" onChange={(event) => onProgress({ ...progress, evidence: event.target.value, approved: false })} />
        <div className="aw-approval">
          <b id="aw-approval">{t("diffApproved")}</b>
          {checks !== "unknown" && !progress.evidence.trim() && <span className="rv-warn" data-tip={t("noCommandAndResultRecorded")}>{t("missingEvidence")}</span>}
          {progress.sentAt !== undefined && <time className="ws-time" data-tip={t("commentsSentTime", { time: exactTime(progress.sentAt) })}><SendIcon />{shortAge(progress.sentAt)}</time>}
          <Switch labelledBy="aw-approval" checked={isWhole && progress.approved} disabled={!canReview} onChange={(approved) => onProgress({ ...progress, approved })} />
        </div>
      </fieldset>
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
        {comments.length === 0 && !removed && <p className="ws-none">{t("noComments")}</p>}
      </div>
      {problem && (
        <p className="ws-problem" role="alert">
          <StatusIcon state="failed" />
          <span>{problem}</span>
        </p>
      )}
      <footer className="ws-panel-foot" aria-live="polite">
        <Button icon={done === "copied" ? <CheckIcon /> : <CopyIcon />} disabled={comments.length === 0} onClick={() => void deliver()}>
          {done === "copied" ? t("copied") : t("copyRequest")}
        </Button>
        <span>
          <Button icon={<SendIcon />} variant="primary" disabled={comments.length === 0 || !choice || !report || diff.isBusy || !!diff.failure} onClick={() => choice && onCompose({
            worktree: choice.path,
            instruction: text(),
            attachments: [],
            onSent: () => onProgress({ ...progress, approved: false, checks: "unknown", evidence: "", sentAt: Date.now() }),
          })}>
            {t("previewAndSend")}
          </Button>
        </span>
      </footer>
    </Pane>
  );
}
