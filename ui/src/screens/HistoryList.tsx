import { useCallback, useEffect, useRef, useState } from "react";
import { listPastSessions } from "../core";
import type { PastSession, PastSessionList } from "../core";
import { AgentBrandIcon, ChevronDownIcon, SearchField, UnlinkIcon } from "../kit";
import { folderName, groupByDay, markParts, runningCopy, skipLabel, skippedTotals, titleOf } from "../pastSessions";
import { count, exactTime, shortAge } from "../format";
import { AgentState, stateName } from "./AgentParts";
import type { ShownAgent } from "./useAgents";
import { FailureNotice } from "./FailureNotice";
import { useAnswer } from "./useReview";
import { t } from "../language";

const SEARCH_DELAY = 150;

export interface HistoryListProps {
  root: string | undefined;
  turn: number;
  active: ShownAgent[];
  shownPast: string | undefined;
  onPast: (session: PastSession, isPinned: boolean) => void;
}

export const Marked = ({ text, query }: { text: string; query: string }) => <>{markParts(text, query).map((part, index) => (part.isMatch ? <mark key={index}>{part.text}</mark> : part.text))}</>;

function Row({ session, live, query, now, isShown, onPast }: { session: PastSession; live: ShownAgent | undefined; query: string; now: number; isShown: boolean; onPast: HistoryListProps["onPast"] }) {
  const tip = [titleOf(session), session.folder, session.branch, exactTime(session.last_active_at)].filter(Boolean).join("\n");
  return (
    <li>
      <button type="button" className="ws-session hs-session" aria-current={isShown || undefined} data-tip={tip} data-tip-side="right" onClick={() => onPast(session, false)} onDoubleClick={() => onPast(session, true)}>
        <AgentBrandIcon family={session.agent} />
        <span className="ws-session-text">
          <b>
            <Marked text={titleOf(session)} query={query} />
          </b>
          <span className="hs-when">
            {live && <span role="img" aria-label={stateName(live)}><AgentState session={live} /></span>}
            <time className="ws-time" data-tip={exactTime(session.last_active_at)}>{shortAge(session.last_active_at, now)}</time>
          </span>
          <small className="hs-place">
            <span>{session.agent}</span>
            <span data-missing={!session.folder_exists || undefined}>
              {!session.folder_exists && <UnlinkIcon />}
              {folderName(session.folder)}
            </span>
            <span>{t("countTurns", { count: count(session.turns) })}</span>
          </small>
          {session.excerpt !== null && (
            <small className="hs-match">
              <Marked text={session.excerpt} query={query} />
            </small>
          )}
        </span>
      </button>
    </li>
  );
}

const uncounted = ({ elsewhere, subagents, empty, capped, partly_searched }: PastSessionList) =>
  [
    { label: t("inAnotherFolder"), total: elsewhere },
    { label: t("fromASubagent"), total: subagents },
    { label: t("noTurnsYet"), total: empty },
    { label: t("notEverythingIsShown"), total: capped, tip: t("over500Sessions") },
    { label: t("notAllContentWasSearched"), total: partly_searched, tip: t("sessionIsTooLongOnlyIts") },
  ].filter(({ total }) => total > 0);

function Sources({ list }: { list: PastSessionList }) {
  const [isOpen, setOpen] = useState(false);
  const reasons = skippedTotals(list.skipped).map(({ label, total }) => `${label} ${count(total)}`);
  return (
    <footer className="hs-sources" aria-label={t("sourcesRead")}>
      {list.sources.map(({ agent, path, files }) => (
        <p key={agent} data-tip={t("countAgentRecords", { count: count(files), agent })} data-tip-side="right">
          <code>{path}</code>
          <em>{count(files)}</em>
        </p>
      ))}
      {uncounted(list).map(({ label, total, tip }) => (
        <p key={label} data-tip={tip} data-tip-side="right">
          <span>{label}</span>
          <em>{count(total)}</em>
        </p>
      ))}
      {list.skipped.length > 0 && (
        <>
          <button type="button" className="ac-count" aria-expanded={isOpen} data-tip={reasons.join("\n")} data-tip-side="right" onClick={() => setOpen(!isOpen)}>
            <ChevronDownIcon />
            <b>{t("countSkipped", { count: count(list.skipped.length) })}</b>
          </button>
          {isOpen && (
            <ul>
              {list.skipped.map(({ path, reason, detail }) => (
                <li key={path} data-tip={`${path}\n${detail}`} data-tip-side="right">
                  <code>{folderName(path)}</code>
                  <em>{skipLabel(reason)}</em>
                </li>
              ))}
            </ul>
          )}
        </>
      )}
    </footer>
  );
}

export function HistoryList({ root, turn, active, shownPast, onPast }: HistoryListProps) {
  const [text, setText] = useState("");
  const [query, setQuery] = useState("");
  const [closed, setClosed] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    const timer = window.setTimeout(() => setQuery(text.trim()), SEARCH_DELAY);
    return () => window.clearTimeout(timer);
  }, [text]);
  const read = useRef<string>(undefined);
  const ask = useCallback(() => {
    const wanted = `${turn}:${root}`;
    const isStale = read.current !== wanted;
    read.current = wanted;
    return listPastSessions(query, isStale).then((answer) => ({ ...answer, data: { ...answer.data, query } }));
  }, [query, root, turn]);
  const answer = useAnswer(ask);
  const last = useRef(answer.data);
  if (answer.data) last.current = answer.data;
  const list = answer.failure ? undefined : (answer.data ?? last.current);
  const now = Date.now();
  const toggle = (title: string) => setClosed((titles) => (titles.has(title) ? new Set([...titles].filter((item) => item !== title)) : new Set([...titles, title])));

  return (
    <div className="hs-list">
      <SearchField label={t("searchPastSessions")} placeholder={t("searchPastSessions")} value={text} onChange={setText} onSubmit={setQuery} />
      <div className="ws-tree hs-groups" aria-busy={answer.isBusy}>
        {answer.failure && <FailureNotice title={t("cannotReadHistory")} failure={answer.failure} />}
        {list?.sessions.length === 0 && <p className="ws-none">{list.query === "" ? t("noPastSessions") : t("noMatchInCountSessions", { count: count(list.total) })}</p>}
        {list &&
          groupByDay(list.sessions, now).map(({ title, sessions }) => (
            <section key={title} aria-label={title}>
              <button type="button" className="ws-repository" aria-expanded={!closed.has(title)} onClick={() => toggle(title)}>
                <ChevronDownIcon />
                <b>{title}</b>
                <em className="ac-total">{count(sessions.length)}</em>
              </button>
              {!closed.has(title) && (
                <ul>
                  {sessions.map((session) => (
                    <Row key={session.id} session={session} live={runningCopy(session, active)} query={list.query} now={now} isShown={session.id === shownPast} onPast={onPast} />
                  ))}
                </ul>
              )}
            </section>
          ))}
      </div>
      {list && <Sources list={list} />}
    </div>
  );
}
