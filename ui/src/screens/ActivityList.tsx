import { useState } from "react";
import type { ReviewItem } from "../agentWorkflow";
import { groupByState, needsAttention, problemOf, treeActivity, unassigned } from "../activity";
import type { TreeActivity } from "../activity";
import { providerLabel } from "../agentText";
import type { BranchStatus, ChangedFile, Failure, WorktreeList } from "../core";
import { count, sessionNumber } from "../format";
import { AgentBrandIcon, AgentIcon, ChevronDownIcon, ClockIcon, FileIcon, IconButton, RefreshIcon, SegmentedControl, StatusIcon, WorktreeIcon } from "../kit";
import { AgentAge, AgentState, BranchTrail, ProviderMark, ReviewMark, agentTip, stateName } from "./AgentParts";
import { FailureNotice } from "./FailureNotice";
import { HistoryList } from "./HistoryList";
import type { HistoryListProps } from "./HistoryList";
import { PathName, StatusLetter } from "./ReviewFiles";
import { WorktreeListFailure, WorktreeTree } from "./WorktreeTree";
import type { WorktreeTreeProps } from "./WorktreeTree";
import type { ShownAgent } from "./useAgents";
import type { Answer } from "./useReview";
import { ownTrail } from "./worktrees";
import { currentLocale, t } from "../language";

const SHOWN = 5;
const LOOSE = "loose";
const clock = (milliseconds: number) => new Date(milliseconds).toLocaleTimeString(currentLocale());

interface ActivityListProps {
  list: Answer<WorktreeList>;
  failure: Failure | undefined;
  sessions: ShownAgent[];
  branches: BranchStatus[];
  reviews: ReviewItem[];
  shownSession: number | undefined;
  onSession: (session: ShownAgent) => void;
  onReview: (worktree: string) => void;
  onChange: (worktree: string, path: string) => void;
}

function ChangeRow({ file, others, onOpen }: { file: ChangedFile; others: string[]; onOpen: () => void }) {
  const together = t("alsoRunningThenOthers", { others: others.join(", ") });
  const tip = [file.path, t("changedAtTime", { time: clock(file.changed_at) }), ...(others.length > 0 ? [together] : [])].join("\n");
  return (
    <li>
      <button type="button" className="ac-file" data-tip={tip} data-tip-side="right" onClick={onOpen}>
        <StatusLetter file={{ status: file.status, old_path: null }} />
        <FileIcon path={file.path} status={file.status} />
        <PathName path={file.path} />
        {others.length > 0 && (
          <em role="img" aria-label={together}>
            <AgentIcon />
            {others.length + 1}
          </em>
        )}
      </button>
    </li>
  );
}

interface ChangesProps {
  files: ChangedFile[];
  omitted: number;
  isGuess?: boolean;
  isShown?: boolean;
  othersOf: (file: ChangedFile) => string[];
  onOpen: (path: string) => void;
}

function Changes({ files, omitted, isGuess = false, isShown = false, othersOf, onOpen }: ChangesProps) {
  const [picked, setPicked] = useState<boolean>();
  const [showsAll, setShowsAll] = useState(false);
  if (files.length + omitted === 0) return null;
  const isOpen = picked ?? isShown;
  const shown = showsAll ? files : files.slice(0, SHOWN);
  return (
    <div className="ac-files">
      <button type="button" className="ac-count" aria-expanded={isOpen} onClick={() => setPicked(!isOpen)}>
        <ChevronDownIcon />
        <b>{t("countFiles", { count: count(files.length + omitted) })}</b>
        {isGuess && (
          <em data-tip={t("assignedToTheAgentRunningWhen")} data-tip-side="right">
            {t("guessed")}
          </em>
        )}
      </button>
      {isOpen && (
        <ul>
          {shown.map((file) => (
            <ChangeRow key={file.path} file={file} others={othersOf(file)} onOpen={() => onOpen(file.path)} />
          ))}
          {files.length > shown.length && (
            <li>
              <button type="button" className="ac-more" onClick={() => setShowsAll(true)}>
                {t("countMore", { count: count(files.length - shown.length) })}
              </button>
            </li>
          )}
          {omitted > 0 && (
            <li className="ac-omitted" data-tip={t("filesThatMayContainSecretsDotfiles")} data-tip-side="right">
              {t("countHidden", { count: count(omitted) })}
            </li>
          )}
        </ul>
      )}
    </div>
  );
}

function GroupTitle({ title, tip, total, isOpen, onToggle }: { title: string; tip?: string; total: number; isOpen: boolean; onToggle: () => void }) {
  return (
    <button type="button" className="ws-repository" aria-expanded={isOpen} onClick={onToggle}>
      <ChevronDownIcon />
      <b data-tip={tip} data-tip-side="right">{title}</b>
      <em className="ac-total">{count(total)}</em>
    </button>
  );
}

function FilesProblem({ error }: { error: NonNullable<TreeActivity["error"]> }) {
  return (
    <p className="ws-problem ac-tree-problem" role="alert" data-tip={[error.message, ...error.causes].join("\n")} data-tip-side="right">
      <StatusIcon state="failed" />
      <span>{t("cannotReadChangedFilesError", { error: problemOf(error) })}</span>
    </p>
  );
}

export function ActivityList({ list, failure, sessions, branches, reviews, shownSession, onSession, onReview, onChange }: ActivityListProps) {
  const [closed, setClosed] = useState<Set<string>>(new Set());
  const placeOf = (path: string) => list.data?.worktrees.find((item) => item.path === path);
  const nameOf = (id: number) => sessions.find((session) => session.id === id)?.name ?? sessionNumber(id);
  const toggle = (group: string) =>
    setClosed((groups) => {
      const next = new Set(groups);
      if (!next.delete(group)) next.add(group);
      return next;
    });
  const loose = unassigned(sessions, branches);

  const row = (session: ShownAgent) => {
    const item = placeOf(session.worktree);
    const { files, omitted, isShared, error } = treeActivity(session, sessions, branches);
    const isShown = session.id === shownSession;
    const review = reviews.find((item) => item.session.id === session.id);
    return (
      <li key={session.id} className="ac-agent aw-row">
        <button
          type="button"
          className="ws-session"
          aria-current={isShown || undefined}
          aria-label={[session.name, item?.repository, stateName(session), providerLabel(session.provider)].filter(Boolean).join(", ")}
          data-tip={agentTip(session)}
          data-tip-side="right"
          onClick={() => onSession(session)}
        >
          <AgentState session={session} />
          <span className="ws-session-text">
            <span className="ac-name">
              <AgentBrandIcon family={session.family} size={14} />
              <b>{session.name}</b>
              <small data-tip-overflow="">{item?.repository ?? session.worktree}</small>
              <ProviderMark provider={session.provider} />
            </span>
            <AgentAge session={session} />
            <BranchTrail status={ownTrail(session, sessions, branches)} branch={item?.branch ?? session.branch} />
          </span>
        </button>
        {review && <ReviewMark reason={review.reason} onOpen={() => onReview(session.worktree)} />}
        {error ? (
          <FilesProblem error={error} />
        ) : (
          <Changes
            files={files}
            omitted={omitted}
            isGuess={isShared}
            isShown={isShown}
            othersOf={(file) => file.sessions.filter((id) => id !== session.id).map(nameOf)}
            onOpen={(path) => onChange(session.worktree, path)}
          />
        )}
      </li>
    );
  };

  return (
    <div className="ws-tree ac-list">
      <WorktreeListFailure list={list} />
      {failure && <FailureNotice title={t("cannotReadAgents")} failure={failure} />}
      {!failure && sessions.length === 0 && <p className="ws-none">{t("noAgents")}</p>}
      {groupByState(sessions).map(({ state, title, sessions: inside }) => (
        <section key={state} aria-label={title}>
          <GroupTitle title={title} total={inside.length} isOpen={!closed.has(state)} onToggle={() => toggle(state)} />
          {!closed.has(state) && <ul>{inside.map(row)}</ul>}
        </section>
      ))}
      {loose.length > 0 && (
        <section aria-label={t("noAgent")}>
          <GroupTitle
            title={t("noAgent")}
            tip={t("noAgentWasRunningWhenThe")}
            total={loose.reduce((sum, { files, omitted }) => sum + files.length + omitted, 0)}
            isOpen={!closed.has(LOOSE)}
            onToggle={() => toggle(LOOSE)}
          />
          {!closed.has(LOOSE) &&
            loose.map(({ worktree, files, omitted }) => (
              <div key={worktree} className="ac-loose">
                <span className="ac-place">
                  <small data-tip-overflow="">{placeOf(worktree)?.repository ?? worktree}</small>
                  <BranchTrail status={undefined} branch={placeOf(worktree)?.branch ?? "HEAD"} />
                </span>
                <Changes files={files} omitted={omitted} othersOf={() => []} onOpen={(path) => onChange(worktree, path)} />
              </div>
            ))}
        </section>
      )}
    </div>
  );
}

export function SidebarLists({ onChange, root, shownPast, onPast, ...tree }: WorktreeTreeProps & Pick<ActivityListProps, "onChange"> & Omit<HistoryListProps, "turn" | "active">) {
  const [shown, setShown] = useState<"worktrees" | "agents" | "history">("worktrees");
  const [historyTurn, setHistoryTurn] = useState(0);
  const isWanted = needsAttention(tree.sessions) || tree.reviews.length > 0;
  return (
    <>
      <header className="ac-head">
        <SegmentedControl
          label={t("sortBy")}
          value={shown}
          onChange={setShown}
          options={[
            { value: "worktrees", label: t("worktrees"), icon: <WorktreeIcon /> },
            {
              value: "agents",
              label: t("agents"),
              icon: (
                <span className="ac-mark" data-wanted={isWanted || undefined} role={isWanted ? "img" : undefined} aria-label={isWanted ? t("someSessionsAreWaitingFailedOr") : undefined}>
                  <AgentIcon />
                </span>
              ),
            },
            { value: "history", label: t("history"), icon: <ClockIcon /> },
          ]}
        />
        <IconButton label={t("reload")} disabled={shown !== "history" && tree.list.isBusy} onClick={() => (shown === "history" ? setHistoryTurn((turn) => turn + 1) : tree.list.reload())}>
          <RefreshIcon />
        </IconButton>
      </header>
      {shown === "worktrees" && <WorktreeTree {...tree} />}
      {shown === "agents" && <ActivityList {...tree} onChange={onChange} />}
      {shown === "history" && (
        <>
          <HistoryList key={root} active={tree.sessions} root={root} turn={historyTurn} shownPast={shownPast} onPast={onPast} />
          <div className="hs-collapsed">
            <WorktreeTree {...tree} />
          </div>
        </>
      )}
    </>
  );
}
