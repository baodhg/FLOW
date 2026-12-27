import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import type { Failure } from "../core";
import { launchAdvice } from "../agentText";
import { failureReason } from "../core";
import { AttentionCard, Button, CheckIcon, ErrorNotice, RefreshIcon, StopIcon, SwapIcon } from "../kit";

const DESCRIPTIONS: Record<string, string> = {
  cursor_invalid: "Trang kế không thuộc câu tìm này. Tìm lại để xem từ đầu.",
  cursor_stale: "Repo đã đổi sau trang trước. Tìm lại để xem từ đầu.",
  workspace_unreadable: "Không mở được thư mục đã chọn. Kiểm quyền đọc hoặc mở thư mục khác.",
};

export function FailureNotice({ title, failure, children }: { title: string; failure: Failure; children?: ReactNode }) {
  return (
    <ErrorNotice
      title={title}
      description={failure.error.code === "invalid_argument" ? failure.error.message : DESCRIPTIONS[failure.error.code] ?? "Nguyên nhân nằm ở phần chi tiết."}
      error={failure.error}
      requestId={failure.meta.request_id}
      labels={{ details: "Chi tiết", code: "Mã lỗi", message: "Nội dung", causes: "Nguyên nhân", requestId: "Mã yêu cầu" }}
    >
      {children}
    </ErrorNotice>
  );
}

export interface LaunchIssue {
  failure: Failure;
  failedAt: number;
}

interface LaunchNoticeProps {
  issue: LaunchIssue;
  action: string;
  detail: string;
  disabled: boolean;
  retry: () => void;
  dismiss: () => void;
  settings: () => void;
}

export function LaunchNotice({ issue, action, detail, disabled, retry, dismiss, settings }: LaunchNoticeProps) {
  const { failure, failedAt } = issue;
  const notice = useRef<HTMLDivElement>(null);
  const [now, setNow] = useState(Date.now);
  const [confirming, setConfirming] = useState(false);
  useEffect(() => { notice.current?.focus(); }, [issue, confirming]);
  const advice = launchAdvice(failure.error.code, failure.recovery, failedAt, now);
  const waiting = !!advice?.seconds;
  useEffect(() => {
    if (!waiting) return;
    const timer = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(timer);
  }, [waiting]);
  const cancel = () => confirming ? setConfirming(false) : dismiss();
  return <div ref={notice} tabIndex={-1} role="alert" className="ws-launch-notice" onKeyDown={event => {
    if (event.repeat && event.key === "Enter") event.preventDefault();
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      cancel();
    }
  }}>
    <AttentionCard active reference={action}
      age={waiting ? `Còn ${advice?.seconds} giây` : undefined}
      title={confirming ? action + "?" : advice?.title ?? "Không mở được phiên"}
      detail={confirming ? detail : failureReason(failure)}>
      {confirming ? <Button icon={<CheckIcon />} variant="primary" disabled={disabled} onClick={retry}>Xác nhận</Button>
        : advice?.seconds !== undefined && <Button icon={<RefreshIcon />} variant="primary" disabled={disabled || waiting}
          onClick={() => advice.confirm ? setConfirming(true) : retry()}>Thử lại</Button>}
      {!confirming && advice?.changeModel && <Button icon={<SwapIcon />} onClick={settings}>Đổi model</Button>}
      <Button icon={<StopIcon />} onClick={cancel}>Huỷ</Button>
    </AttentionCard>
  </div>;
}
