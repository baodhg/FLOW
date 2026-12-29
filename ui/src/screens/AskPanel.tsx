import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { elapsed, limitName, projectFacts, reasonNames, toSteps } from "../ask";
import type { AskCitation, AskEntry, AskReport } from "../ask";
import { count, exactTime } from "../format";
import { BranchIcon, Button, ChevronDownIcon, Citation, IconButton, MachineIcon, Pane, RefreshIcon, SendIcon, SettingsIcon, StatusIcon, StepList, StopIcon, TrashIcon } from "../kit";
import type { StatusIconState, StepState } from "../kit";
import type { AskState } from "./useAsk";
import { labels, t } from "../language";

const STATES: Record<AskEntry["state"], { icon: StatusIconState; name: string }> = {
  running: { icon: "current", get name() { return t("searching"); } },
  answered: { icon: "done", get name() { return t("answered"); } },
  insufficient: { icon: "idle", get name() { return t("missingEvidence"); } },
  failed: { icon: "failed", get name() { return t("error"); } },
  cancelled: { icon: "idle", get name() { return t("stopped"); } },
};
const STEP_STATES: Record<StepState, string> = labels({ done: "doneAskPanel", current: "inProgressAskPanel", waiting: "stoppedAskPanel", failed: "errorAskPanel" });

interface AskPanelProps {
  state: AskState;
  place: string;
  focusTurn: number;
  onOpen: (worktree: string, citation: AskCitation) => void;
  onModelSettings: () => void;
}

function useNow(isTicking: boolean): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (!isTicking) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [isTicking]);
  return now;
}

function Trace({ entry, report }: { entry: AskEntry; report: AskReport | undefined }) {
  const facts: [string, number][] = report
    ? [
        [t("passagesRead"), report.sources.length],
        [t("resultsLeftOut"), report.omitted_results],
        [t("linesShortened"), report.shortened_lines],
        [t("failedToolCalls"), report.tool_errors],
      ]
    : [];
  const noRules = entry.answer?.warnings.find(({ code }) => code === "harness_failed");
  return (
    <details className="ask-trace">
      <summary>
        <ChevronDownIcon />
        <span>{t("countSteps", { count: count(entry.steps.length) })}</span>
        <time>{elapsed(entry.startedAt, entry.endedAt ?? entry.startedAt)}</time>
      </summary>
      <StepList label={t("stepsTaken")} stateLabels={STEP_STATES} steps={toSteps(entry)} />
      <ul>
        {noRules && <li data-tip={noRules.message}>{t("noProjectRulesAttached")}</li>}
        {[...projectFacts(entry.project), ...facts.filter(([, amount]) => amount > 0)].map(([label, amount]) => (
          <li key={label}>
            <b>{count(amount)}</b> {label}
          </li>
        ))}
      </ul>
      {report?.model && <code data-tip-overflow="">{report.model.name}</code>}
    </details>
  );
}

function Answer({ report, isPicked, onPick }: { report: AskReport; isPicked: (key: string) => boolean; onPick: (key: string, citation: AskCitation) => void }) {
  return (
    <>
      {report.statements.map((statement, index) => (
        <div key={index} className="ask-statement">
          <p>{statement.text}</p>
          <span>
            {statement.citations.map((citation, at) => (
              <Citation key={at} path={citation.path} line={citation.start_line} selected={isPicked(`${index}:${at}`)} onSelect={() => onPick(`${index}:${at}`, citation)} />
            ))}
          </span>
        </div>
      ))}
      {[...report.missing.map((text) => ({ label: t("missing"), text })), ...report.limits.map((code) => ({ label: t("limitReached"), text: limitName(code) }))].map(({ label, text }, index) => (
        <p key={index} className="ask-gap">
          <b>{label}</b> {text}
        </p>
      ))}
      {report.unverified.length > 0 && (
        <details className="ask-dropped">
          <summary>
            <ChevronDownIcon />
            <span>{t("countClaimsRejected", { count: count(report.unverified.length) })}</span>
          </summary>
          <ul>
            {report.unverified.map((text, index) => (
              <li key={index}>
                {text}
                <small>{reasonNames(report.unverified_reasons[index] ?? [])}</small>
              </li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}

export function AskPanel({ state, place, focusTurn, onOpen, onModelSettings }: AskPanelProps) {
  const { entries, running, busyElsewhere, draft, setDraft, ask, stop, clear } = state;
  const busy = running !== undefined || busyElsewhere !== undefined;
  const now = useNow(running !== undefined);
  const [picked, setPicked] = useState<string>();
  const [toggled, setToggled] = useState<Record<string, boolean>>({});
  const field = useRef<HTMLTextAreaElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const latest = entries.at(-1);

  useEffect(() => field.current?.focus(), [focusTurn]);
  useLayoutEffect(() => {
    if (list.current && latest?.state === "running") list.current.scrollTop = list.current.scrollHeight;
  }, [latest?.id, latest?.steps.length]);
  useLayoutEffect(() => {
    if (!field.current) return;
    field.current.style.height = "auto";
    field.current.style.height = `${Math.min(field.current.scrollHeight, 140)}px`;
    const root = field.current.closest<HTMLElement>(".fl-root");
    root?.style.setProperty("--ask-composer-space", `${(field.current.form?.offsetHeight ?? 0) + 8}px`);
    return () => void root?.style.removeProperty("--ask-composer-space");
  }, [draft]);

  const submit = () => {
    const question = draft.trim();
    if (question && !busy) ask(question, place);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
    event.preventDefault();
    submit();
  };

  return (
    <div className="rv-panel">
      <Pane
        title={t("askCode")}
        bar={
          <div className="ask-title">
            <b>{t("askCode")}</b>
            <span role="img" aria-label={t("runsOnThisMachine")} data-tip={t("runsOnThisMachine")}><MachineIcon /></span>
            <i />
            {entries.some((entry) => entry.state !== "running") && (
              <IconButton isDanger label={t("clearQuestions")} onClick={clear}>
                <TrashIcon />
              </IconButton>
            )}
          </div>
        }
      >
        <div ref={list} className="ask-list" role="log" aria-label={t("questions")}>
          {entries.map((entry) => {
            const isLatest = entry === latest;
            const isOpen = toggled[entry.id] ?? isLatest;
            const { icon, name } = STATES[entry.state];
            const report = entry.answer?.data;
            return (
              <article key={entry.id} aria-label={entry.question}>
                <button type="button" className="ask-question" aria-expanded={isOpen} onClick={() => setToggled((all) => ({ ...all, [entry.id]: !isOpen }))}>
                  <span role="img" aria-label={name} data-tip={name}><StatusIcon state={icon} /></span>
                  <b>{entry.question}</b>
                  <time data-tip={[entry.place, exactTime(entry.startedAt)].join("\n")}>{elapsed(entry.startedAt, entry.endedAt ?? now)}</time>
                </button>
                {isOpen && (
                  <div className="ask-body">
                    {entry.state === "running" && (
                      <StepList label={t("steps")} stateLabels={STEP_STATES} steps={toSteps(entry)} isGrowing />
                    )}
                    {entry.state === "insufficient" && <p className="ask-verdict">{t("missingEvidence")}</p>}
                    {entry.state === "cancelled" && <p className="ask-verdict">{t("stopped")}</p>}
                    {report && <Answer report={report} isPicked={(key) => picked === `${entry.id}:${key}`} onPick={(key, citation) => {
                      setPicked(`${entry.id}:${key}`);
                      onOpen(entry.worktree, citation);
                    }} />}
                    {entry.failure && (
                      <div className="ask-failure" role="alert">
                        <b>{entry.failure.error.code === "model_unreachable" ? t("modelIsNotRunning") : entry.failure.error.code === "model_loading" ? t("modelIsLoadingAskPanel") : t("cannotAnswer")}</b>
                        <p lang="en">{[entry.failure.error.message, ...entry.failure.error.causes].join(": ")}</p>
                        <span>
                          <Button icon={<RefreshIcon />} disabled={busy} onClick={() => ask(entry.question, entry.place)}>{t("askAgain")}</Button>
                          <Button icon={<SettingsIcon />} onClick={onModelSettings}>{t("modelSettings")}</Button>
                        </span>
                      </div>
                    )}
                    {entry.state !== "running" && entry.steps.length > 0 && <Trace entry={entry} report={report} />}
                  </div>
                )}
              </article>
            );
          })}
        </div>
        <form
          className="ask-composer"
          onSubmit={(event) => {
            event.preventDefault();
            submit();
          }}
        >
          <textarea ref={field} rows={1} aria-label={t("questionAboutTheCode")} placeholder={t("askAboutTheCode")} value={draft} onChange={(event) => setDraft(event.target.value)} onKeyDown={onKeyDown} />
          <footer>
            <span data-tip-overflow=""><BranchIcon />{busyElsewhere === undefined ? place : t("alreadyAskingInPlace", { place: busyElsewhere })}</span>
            {running ? (
              <IconButton key="stop" className="ask-send" label={t("stop")} onClick={stop}>
                <StopIcon />
              </IconButton>
            ) : (
              <IconButton key="send" className="ask-send" type="submit" label={t("ask")} shortcut="⏎" disabled={busy || !draft.trim()}>
                <SendIcon />
              </IconButton>
            )}
          </footer>
        </form>
      </Pane>
    </div>
  );
}
