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
import { t } from "../language";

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
  if (failure) return <FailureNotice title={t("cannotReadTheRecord")} failure={failure} />;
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
            {t("openSession")}
          </Button>
        ) : (
          <Button icon={<UndoIcon />} disabled={!!issue} variant="primary" aria-disabled={block !== undefined || isBusy || undefined} aria-description={block} data-tip={block} data-tip-side="bottom" onClick={() => block === undefined && !isBusy && void resume()}>
            {t("continue")}
          </Button>
        )}
      </header>
      {issue && !running && <LaunchNotice issue={issue} action={t("continueSession")}
        detail={t("reopenTheAgentSessionInFolder", { agent: session.agent, folder: session.folder })}
        disabled={isBusy || block !== undefined} retry={() => void resume()} dismiss={() => setIssue(undefined)}
        settings={() => { setIssue(undefined); onSettings(); }} />}
      {problem && (
        <p className="ws-problem" role="alert">
          <StatusIcon state="failed" />
          <span>{problem}</span>
        </p>
      )}
      <div ref={list} className="hs-turns" role="log" aria-label={t("latestTurns")} tabIndex={0}>
        {earlier_turns > 0 && (
          <button type="button" className="hs-earlier" disabled={isBusy} onClick={() => void showEarlier()}>
            {t("countEarlierTurns", { count: count(earlier_turns) })}
          </button>
        )}
        {turns.map((turn, index) => (
          <article key={earlier_turns + index} data-speaker={turn.speaker}>
            <header>
              <b>
                {turn.speaker !== "user" && <AgentBrandIcon family={session.agent} size={13} />}
                {turn.speaker === "user" ? t("you") : session.agent}
              </b>
              <time className="ws-time" data-tip={exactTime(turn.at)}>{shortAge(turn.at)}</time>
            </header>
            {turn.omitted_characters > 0 && <small>{t("firstCountCharactersOmitted", { count: count(turn.omitted_characters) })}</small>}
            <p>{turn.text}</p>
          </article>
        ))}
      </div>
      <footer className="hs-origin">
        <span>{t("readOnly")}</span>
        <code data-tip-overflow="">{path}</code>
        {hidden_items > 0 && <em data-tip={t("toolCommandsReasoningImagesAndSystem")}>{t("countHiddenItems", { count: count(hidden_items) })}</em>}
        {redacted_lines > 0 && <em>{t("countRedactedLinesHistoryTab", { count: count(redacted_lines) })}</em>}
        {unread_lines > 0 && <em data-tip={t("theAgentIsStillWritingThe")}>{t("countUnreadLines", { count: count(unread_lines) })}</em>}
      </footer>
    </div>
  );
}
