import { useCallback, useLayoutEffect, useRef, useState } from "react";
import { readPastSession, resumePastSession, toFailure } from "../core";
import type { AgentSession, PastSessionPage } from "../core";
import { count, exactTime, shortAge } from "../format";
import { AgentBrandIcon, Button, FolderIcon, StatusIcon, UndoIcon, UnlinkIcon } from "../kit";
import { folderName, resumeBlock, runningCopy, withEarlier } from "../pastSessions";
import { AgentState, ProviderMark, stateName } from "./AgentParts";
import { FailureNotice, LaunchNotice, type LaunchIssue } from "./FailureNotice";
import type { Agents } from "./useAgents";
import { useAnswer } from "./useReview";

interface HistoryTabProps {
  id: string;
  agents: Agents;
  onResumed: (session: AgentSession) => Promise<void>;
  onSettings: () => void;
  onOpen: (session: AgentSession) => void;
}

export function HistoryTab({ id, agents, onResumed, onOpen, onSettings }: HistoryTabProps) {
  const ask = useCallback(() => readPastSession(id, null), [id]);
  const { data: last, failure } = useAnswer(ask);
  const [extended, setExtended] = useState<PastSessionPage>();
  const [isBusy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string>();
  const [issue, setIssue] = useState<LaunchIssue>();
  const list = useRef<HTMLDivElement>(null);
  const fromEnd = useRef(0);
  const data = extended ?? last;
  useLayoutEffect(() => {
    if (list.current) list.current.scrollTop = list.current.scrollHeight - fromEnd.current;
  }, [data]);
  if (failure) return <FailureNotice title="Chưa đọc được bản ghi" failure={failure} />;
  if (!data) return <div className="hs-tab" aria-busy="true" />;

  const { session, turns, earlier_turns, redacted_lines, hidden_items, unread_lines, path } = data;
  const running = runningCopy(session, agents.sessions ?? []);
  const block = resumeBlock(session, agents.agents);
  const attempt = async (request: () => Promise<void>) => {
    setBusy(true);
    try {
      await request();
      setProblem(undefined);
    } catch (reason) {
      const { message, causes } = toFailure(reason).error;
      setProblem([message, ...causes].join(": "));
    } finally {
      setBusy(false);
    }
  };
  const resume = () => attempt(async () => {
    if (isBusy || running || block !== undefined) return;
    setIssue(undefined);
    let resumed: AgentSession;
    try {
      resumed = await resumePastSession(id);
    } catch (reason) {
      const failure = toFailure(reason);
      if (!failure.recovery) throw reason;
      setIssue({ failure, failedAt: Date.now() });
      return;
    }
    await onResumed(resumed);
  });
  const showEarlier = () =>
    attempt(async () => {
      const earlier = await readPastSession(id, earlier_turns);
      if (list.current) fromEnd.current = list.current.scrollHeight - list.current.scrollTop;
      setExtended(withEarlier(data, earlier.data));
    });

  return (
    <div className="hs-tab">
      <header className="ws-bar">
        {running && <span role="img" aria-label={stateName(running)}><AgentState session={running} /></span>}
        <AgentBrandIcon family={session.agent} />
        <b>{session.agent}</b>
        <ProviderMark provider={session.provider} />
        <span className="hs-folder" data-missing={!session.folder_exists || undefined} data-tip={[session.folder, session.branch].filter(Boolean).join("\n")}>
          {session.folder_exists ? <FolderIcon /> : <UnlinkIcon />}
          <bdi>{folderName(session.folder)}</bdi>
        </span>
        <i />
        {running ? (
          <Button variant="primary" icon={<AgentBrandIcon family={running.family} />} onClick={() => onOpen(running)}>
            Mở phiên
          </Button>
        ) : (
          <Button icon={<UndoIcon />} disabled={!!issue} variant="primary" aria-disabled={block !== undefined || isBusy || undefined} aria-description={block} data-tip={block} data-tip-side="bottom" onClick={() => block === undefined && !isBusy && void resume()}>
            Tiếp tục
          </Button>
        )}
      </header>
      {issue && !running && <LaunchNotice issue={issue} action="Tiếp tục phiên"
        detail={`Mở lại phiên ${session.agent} trong ${session.folder}. Không gửi lại tin nhắn.`}
        disabled={isBusy || block !== undefined} retry={() => void resume()} dismiss={() => setIssue(undefined)}
        settings={() => { setIssue(undefined); onSettings(); }} />}
      {problem && (
        <p className="ws-problem" role="alert">
          <StatusIcon state="failed" />
          <span>{problem}</span>
        </p>
      )}
      <div ref={list} className="hs-turns" role="log" aria-label="Các lượt cuối" tabIndex={0}>
        {earlier_turns > 0 && (
          <button type="button" className="hs-earlier" disabled={isBusy} onClick={() => void showEarlier()}>
            Còn {count(earlier_turns)} lượt trước
          </button>
        )}
        {turns.map((turn, index) => (
          <article key={earlier_turns + index} data-speaker={turn.speaker}>
            <header>
              <b>
                {turn.speaker !== "user" && <AgentBrandIcon family={session.agent} size={13} />}
                {turn.speaker === "user" ? "Bạn" : session.agent}
              </b>
              <time className="ws-time" data-tip={exactTime(turn.at)}>{shortAge(turn.at)}</time>
            </header>
            {turn.omitted_characters > 0 && <small>Bỏ {count(turn.omitted_characters)} ký tự đầu</small>}
            <p>{turn.text}</p>
          </article>
        ))}
      </div>
      <footer className="hs-origin">
        <span>Chỉ đọc</span>
        <code data-tip-overflow="">{path}</code>
        {hidden_items > 0 && <em data-tip="Lệnh công cụ, suy luận, ảnh và nội dung hệ thống">{count(hidden_items)} mục không hiện</em>}
        {redacted_lines > 0 && <em>{count(redacted_lines)} dòng bị che</em>}
        {unread_lines > 0 && <em data-tip="Agent đang ghi dở dòng cuối">{count(unread_lines)} dòng chưa đọc</em>}
      </footer>
    </div>
  );
}
