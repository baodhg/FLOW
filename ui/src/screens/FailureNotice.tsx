import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import type { Failure } from "../core";
import { launchAdvice } from "../agentText";
import { failureReason } from "../core";
import { AttentionCard, Button, CheckIcon, ErrorNotice, RefreshIcon, StopIcon, SwapIcon } from "../kit";
import { labels, t } from "../language";

const DESCRIPTIONS: Record<string, string> = labels({
  cursor_invalid: "theNextPageDoesNotBelong",
  cursor_stale: "theRepoChangedAfterThePrevious",
  workspace_unreadable: "cannotOpenTheChosenFolderCheck",
});

export function FailureNotice({ title, failure, children }: { title: string; failure: Failure; children?: ReactNode }) {
  return (
    <ErrorNotice
      title={title}
      description={failure.error.code === "invalid_argument" ? failure.error.message : DESCRIPTIONS[failure.error.code] ?? t("seeDetailsForTheCause")}
      error={failure.error}
      requestId={failure.meta.request_id}
      labels={{ details: t("details"), code: t("errorCode"), message: t("message"), causes: t("cause"), requestId: t("requestId") }}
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
      age={waiting ? t("secondsSLeft", { seconds: advice!.seconds! }) : undefined}
      title={confirming ? action + "?" : advice?.title ?? t("cannotOpenTheSession")}
      detail={confirming ? detail : failureReason(failure)}>
      {confirming ? <Button icon={<CheckIcon />} variant="primary" disabled={disabled} onClick={retry}>{t("confirm")}</Button>
        : advice?.seconds !== undefined && <Button icon={<RefreshIcon />} variant="primary" disabled={disabled || waiting}
          onClick={() => advice.confirm ? setConfirming(true) : retry()}>{t("retry")}</Button>}
      {!confirming && advice?.changeModel && <Button icon={<SwapIcon />} onClick={settings}>{t("changeModel")}</Button>}
      <Button icon={<StopIcon />} onClick={cancel}>{t("cancel")}</Button>
    </AttentionCard>
  </div>;
}
