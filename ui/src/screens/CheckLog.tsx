import { useEffect, useRef, useState } from "react";
import { hasLog, lastError, lineText, logText } from "../checkLog";
import { copyText } from "../clipboard";
import { failureReason, readCheckLog } from "../core";
import type { Check, CheckLog as Log } from "../core";
import { count } from "../format";
import { Button, CheckIcon, CloseIcon, CopyIcon, IconButton, OpenFileIcon, RefreshIcon, SendIcon } from "../kit";
import { t } from "../language";
import { CheckMark, Took } from "./PullParts";
import "./checkLog.css";

export function CheckLog({ worktree, check, onAssign, onOpenPage, onClose }: { worktree: string; check: Check; onAssign: (log: Log) => void; onOpenPage: () => void; onClose: () => void }) {
  const [turn, setTurn] = useState(0);
  const [log, setLog] = useState<Log>();
  const [problem, setProblem] = useState<string>();
  const [isCopied, setCopied] = useState(false);
  const failed = useRef<HTMLDivElement>(null);
  const page = hasLog(check) ? check.page : undefined;
  useEffect(() => {
    if (!page) return;
    let isCurrent = true;
    setProblem(undefined);
    readCheckLog(worktree, page).then(
      (next) => isCurrent && setLog(next),
      (error: unknown) => isCurrent && setProblem(failureReason(error)),
    );
    return () => { isCurrent = false; };
  }, [worktree, page, turn]);
  useEffect(() => void failed.current?.scrollIntoView({ block: "center" }), [log]);
  const copy = (shown: Log) => void copyText(logText(shown)).then(() => setCopied(true), (error: unknown) => setProblem(t("cannotCopyCause", { cause: failureReason(error) })));
  const wanted = log ? lastError(log) : -1;
  return <>
    <header className="cl-head">
      <CheckMark state={check.state} />
      <b data-tip-overflow="">{check.name}</b>
      <Took run={check} />
      <i />
      {!log && !problem && <small role="status">{t("readingHistoryDialog")}</small>}
      {log && check.state === "failed" && <IconButton label={t("assignTask")} onClick={() => onAssign(log)}><SendIcon /></IconButton>}
      {log && <IconButton label={isCopied ? t("copied") : t("copyLog")} onClick={() => copy(log)}>{isCopied ? <CheckIcon /> : <CopyIcon />}</IconButton>}
      <IconButton label={t("openCheckOnGithub", { check: check.name })} onClick={onOpenPage}><OpenFileIcon /></IconButton>
      <IconButton label={t("closeLog")} onClick={onClose}><CloseIcon /></IconButton>
    </header>
    {problem && <div className="cl-problem"><p className="lc-problem" role="alert">{problem}</p>{!log && <Button icon={<RefreshIcon />} onClick={() => setTurn(turn + 1)}>{t("retry")}</Button>}</div>}
    <div className="fl-code cl-body" tabIndex={0} role="region" aria-label={t("logOfCheck", { check: check.name })} aria-busy={!log && !problem}>
      {log && log.omitted_before > 0 && <p>{t("countEarlierLinesNotShown", { count: count(log.omitted_before) })}</p>}
      {log?.lines.map((line, index) => <div key={index} ref={index === wanted ? failed : undefined} data-kind={line.kind}>{lineText(line) || " "}</div>)}
      {log && log.omitted_after > 0 && <p>{t("countLaterLinesNotShown", { count: count(log.omitted_after) })}</p>}
    </div>
  </>;
}
