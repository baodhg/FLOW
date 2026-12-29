import { useEffect, useRef, useState } from "react";
import type { AgentRequest } from "../agentWorkflow";
import { failureReason, listHandoffs, readHandoff } from "../core";
import type { AgentSession, BranchStatus, WorktreeChoice } from "../core";
import { handoffDraft, handoffRoute, handoffEvidence } from "../handoff";
import type { HandoffRead } from "../handoff";
import { AgentBrandIcon, BranchIcon, Button, CloseIcon, FileIcon, IconButton, RefreshIcon, SendIcon, SwapIcon, WorktreeIcon } from "../kit";
import { labels, t } from "../language";
import { sessionNumber } from "../format";
import "./handoff-panel.css";

export interface HandoffActions {
  treeId: string;
  status?: BranchStatus;
  choices: WorktreeChoice[];
  refreshTrees: () => void;
  onOpen: (tree: string) => void;
  onCompose: (draft: AgentRequest) => void;
}

interface Props extends HandoffActions {
  origin: AgentSession;
  onBack: () => void;
}

const status = labels({ in_progress: "inProgressHandoffPanel", done: "done", blocked: "blockedHandoffPanel" });

const comparison = labels({ same: "sameCommit", different: "differentCommit", unknown: "notCompared" });

export function HandoffEvidence({ snapshot, status }: { snapshot: HandoffRead; status?: BranchStatus }) {
  const { source, verification } = snapshot.document;
  const evidence = handoffEvidence(snapshot, status);
  const issue = status && status.worktree === snapshot.target ? status.files_error ?? status.error : undefined;
  return (
    <section className="ho-evidence" aria-label={t("compareCommit")}>
      <div><b>{t("recordedHead")}</b><code data-tip={evidence.head}>{evidence.head?.slice(0, 8) ?? t("unknownHandoffPanel")}</code></div>
      <div>
        <span>{t("source")} <code data-tip={source.commit}>{source.commit === "unknown" ? t("commitUnknown") : source.commit.slice(0, 8)}</code></span>
        <b data-match={evidence.source}>{comparison[evidence.source]}</b>
      </div>
      {issue && <span role="alert">{[issue.message, ...issue.causes].join(": ")}</span>}
      {source.state === "dirty" && <strong>{t("sourceHasUncommittedChanges")}</strong>}
      {source.state === "unknown" && <span>{t("sourceStateUnknown")}</span>}
      {evidence.dirty && <strong>{t("worktreeHasUncommittedChanges")}</strong>}
      {verification.length > 0 && (
        <>
          <span>{t("reportedByTheAgentNotRerun")}</span>
          {verification.map(({ check, result, reference }, index) => (
            <details key={index}>
              <summary><span>{check} — {result}</span> <b data-match={evidence.checks[index]}>{comparison[evidence.checks[index]!]}</b></summary>
              <code>{reference}</code>
            </details>
          ))}
        </>
      )}
    </section>
  );
}

function Checkpoint({ origin, treeId, choices, status: branchStatus, onOpen, onCompose, snapshot }: HandoffActions & { origin: AgentSession; snapshot: HandoffRead }) {
  const [receipt, setReceipt] = useState<AgentSession>();
  const record = snapshot.document;
  const { task, source } = record;
  const route = handoffRoute(origin, snapshot, choices);
  if (!route.allowed) {
    const open = route.open;
    return (
      <div className="ho-block">
        <b>{t("branchOrWorktreeDoesNotMatch")}</b>
        <code>{route.currentBranch ?? t("currentBranchUnknown")} → {source.branch}</code>
        {open !== undefined ? <Button icon={<WorktreeIcon />} onClick={() => onOpen(open)}>{t("openTheRightWorktree")}</Button> :
          <span>{!route.currentBranch ? t("cannotDetermineTheCheckedOutBranch") :
            route.currentBranch !== source.branch ? t("theCurrentWorktreeIsOnAnother") :
            snapshot.target ? t("reopenTheSessionOnTheSaved") : t("cannotFindAMatchingWorktreeWithin")}</span>}
      </div>
    );
  }
  const rows: [string, string[]][] = [
    [t("goal"), [task.goal]], [t("done"), record.completed], [t("inProgress"), record.in_progress], [t("remaining"), record.pending],
    [t("next"), [record.next]], [t("decided"), record.decisions], [t("constraints"), record.constraints],
    [t("unknown"), record.unknowns], [t("omitted"), record.omissions],
  ];
  const compose = () => {
    setReceipt(undefined);
    onCompose({ ...handoffDraft(origin, treeId, snapshot), onSent: setReceipt });
  };
  return (
    <>
      <div className="ho-body">
        <h3>{task.id}</h3>
        <div className="ho-meta">
          <BranchIcon />{source.branch}
          <span>{source.agent}</span><span>{status[task.status]}</span>
        </div>
        <HandoffEvidence snapshot={snapshot} status={branchStatus} />
        <dl>
          {rows.filter(([, lines]) => lines.length > 0).map(([label, lines]) => (
            <div key={label}><dt>{label}</dt><dd>{lines.join("\n")}</dd></div>
          ))}
        </dl>
        {record.attempts.length > 0 && <details><summary>{t("countAttempts", { count: record.attempts.length })}</summary><p>{record.attempts.join("\n")}</p></details>}
        <div className="ho-files">{record.files.map((name, index) => <code key={index}><FileIcon path={name} />{name}</code>)}</div>
      </div>
      <footer>
        {receipt && <span role="status">{t("sent")} <AgentBrandIcon family={receipt.family} /><b>{receipt.name} {sessionNumber(receipt.id)}</b>{receipt.provider}</span>}
        <Button variant="primary" icon={<SendIcon />} onClick={compose}>{t("assignTask")}</Button>
      </footer>
    </>
  );
}

export function HandoffPanel(props: Props) {
  const { treeId, onBack, refreshTrees } = props;
  const title = useRef<HTMLHeadingElement>(null);
  const [turn, refresh] = useState(0);
  const [tasks, setTasks] = useState<[string, string][]>();
  const [task, select] = useState<string>();
  const [snapshot, show] = useState<HandoffRead>();
  const [problem, fail] = useState<string>();
  useEffect(() => title.current?.focus(), []);
  useEffect(() => {
    let active = true;
    refreshTrees();
    void listHandoffs(treeId).then((items) => {
      if (!active) return;
      setTasks(items);
      select((prior) => items.some(([id]) => id === prior) ? prior : items[0]?.[0]);
    }, (error) => { if (active) fail(failureReason(error)); });
    return () => { active = false; };
  }, [treeId, turn, refreshTrees]);
  useEffect(() => {
    if (!task || !tasks) return;
    let active = true;
    void readHandoff(treeId, task).then((record) => {
      if (active) show(record);
    }, (error) => { if (active) fail(failureReason(error)); });
    return () => { active = false; };
  }, [treeId, task, tasks]);
  const clear = () => {
    show(undefined);
    fail(undefined);
  };
  return (
    <section className="ho-panel" aria-label={t("handoff")} onKeyDown={(event) => {
      if (event.key === "Escape" && !(event.target instanceof HTMLSelectElement)) {
        event.stopPropagation();
        onBack();
      }
    }}>
      <div className="ho-head">
        <SwapIcon /><h2 tabIndex={-1} ref={title}>{t("handoff")}</h2>
        {tasks && tasks.length > 1 && (
          <select className="fl-field" aria-label={t("taskHandoffPanel")} value={task} onChange={(event) => { clear(); select(event.target.value); }}>
            {tasks.map(([id]) => <option key={id} value={id}>{id}</option>)}
          </select>
        )}
        <IconButton label={t("reloadHandoff")} onClick={() => { clear(); setTasks(undefined); refresh((value) => value + 1); }}><RefreshIcon /></IconButton>
        <IconButton label={t("backToSession")} onClick={onBack}><CloseIcon /></IconButton>
      </div>
      {problem ? <p role="alert">{problem}</p> : !tasks?.length ? <p role="status">{tasks ? t("noHandoffYet") : t("reading")}</p> :
        snapshot ? <Checkpoint {...props} snapshot={snapshot} /> : <p role="status">{t("reading")}</p>}
    </section>
  );
}
