import { useCallback, useEffect, useState } from "react";
import type { MouseEvent, ReactNode } from "react";
import { failureReason, readDiff, readSessionDiff } from "../core";
import type { BranchStatus, DiffReport, OmittedFile, SessionDiff } from "../core";
import { worktreeRevision } from "../agentWorkflow";
import { unreadTip } from "../omitted";
import type { FileMenuInput } from "../contextMenus";
import { isUntracked, menuInputOf, wholePick } from "../localChanges";
import { guessOf, lineCounts, missedText, rowKey, sessionRows, sharedWith, splitGuesses, sumCounts, unreadable, watchVisibleDiff, type Counts, type DiffSource, type SessionRow } from "../sessionDiff";
import { LineCounts, OmittedMark, PathName, StatusLetter } from "./ReviewFiles";
import { AgentIcon, BranchIcon, CheckIcon, ChevronDownIcon, EyeOffIcon, FileIcon, MinusIcon, OpenFileIcon, TrashIcon, PlusIcon, IconButton, MenuButton } from "../kit";
import { AgentTracking } from "./AgentTracking";
import { Question } from "./Question";
import { ownChanges } from "./ownChanges";
import { useFileMenu } from "./useFileMenu";
import type { FilePlaces } from "./useFileMenu";
import type { LocalChangesState } from "./useLocalChanges";
import "./sessionChanges.css";
import { t } from "../language";
import { sessionNumber } from "../format";

type GitRead = () => ReturnType<typeof readDiff>;
export type TreeRead = (tree: string, revision: string) => ReturnType<typeof readDiff>;

export const revisionOf = (source: DiffSource, branch: BranchStatus | undefined, refresh = 0) => JSON.stringify([source.path, worktreeRevision(branch), refresh]);

interface Input {
  source: DiffSource;
  branch?: BranchStatus;
  refresh?: number;
  readGit: TreeRead;
  local: LocalChangesState;
  places: FilePlaces;
  isSeen: (key: string, row: SessionRow) => boolean;
  opened?: string;
  onOpen: (key: string) => void;
  onSession: (id: number) => void;
  onNewAgent: (worktree: string) => void;
  onLeave?: () => void;
}

const stay = () => {};

export function useSessionFiles({ source, branch, refresh = 0, readGit, local, places, isSeen, opened, onOpen, onSession, onNewAgent, onLeave = stay }: Input) {
  const [result, setResult] = useState<SessionDiff | string>();
  const { id, worktree, isTracked } = source;
  useEffect(() => {
    if (!isTracked) return setResult(undefined);
    return watchVisibleDiff(
      () => !document.hidden,
      () => readSessionDiff(id, worktree),
      setResult,
      (error) => setResult(failureReason(error)),
    );
  }, [id, worktree, isTracked, refresh]);
  const revision = revisionOf(source, branch, refresh);
  const loadGit = useCallback(() => readGit(worktree, revision), [readGit, worktree, revision]);
  const [asked, setAsked] = useState<{ path: string; action: "discard" | "untrack"; seat: Seat }>();
  const [refused, setRefused] = useState<string>();
  const menu = useFileMenu(worktree, places, onLeave);
  const tag = `${source.name} ${sessionNumber(id)}`;
  const verified = typeof result === "object" ? result : undefined;
  const issue = branch?.files_error ?? branch?.error;
  const rows = sessionRows(id, verified?.files ?? [], issue ? [] : branch?.files ?? []);
  const gitPaths = JSON.stringify(rows.filter((row) => !row.verified).map((row) => row.path));
  const git = useGitFiles(loadGit, gitPaths);
  const read = typeof git === "object" ? git : undefined;
  const hidden = new Map(read?.omitted.map((file) => [file.path, file]));
  const counts = lineCounts(rows, read?.files ?? [], read?.omitted);
  const reasonOf = (row: SessionRow) => row.verified ? problemText(row.verified.problem)
    : git === undefined ? t("readingGit") : typeof git === "string" ? git : hidden.has(row.path) ? unreadTip(hidden.get(row.path)!) : t("fileIsMissingFromTheGit");
  const { own, guessed } = splitGuesses(rows, source);
  const groups = [{ branch: undefined as string | undefined, rows: own }, ...(verified?.elsewhere ?? []).map(({ branch, files }) => ({ branch, rows: sessionRows(id, files, []) }))];
  const [here, ...elsewhere] = groups;
  const entries = [here!, { branch: undefined, rows: guessed }, ...elsewhere].flatMap((place) => place.rows.map((row) => ({ key: rowKey(row.path, place.branch), row, branch: place.branch })));
  const apply = async (action: "stage" | "discardPicks", row: SessionRow) => {
    setRefused(undefined);
    const entry = local.entries.find(({ side, path }) => side === "unstaged" && path === row.path);
    if (!entry || !local.data) return;
    try {
      const pick = row.verified ? (await ownChanges(source, local.data)).picks.find(({ path }) => path === row.path) : wholePick(entry);
      if (pick) await local[action]([pick]);
      else setRefused(t("noUnstagedLinesLeftByOwner", { owner: tag, path: row.path }));
    } catch (error) {
      setRefused(failureReason(error));
    }
  };
  const rowTools = (row: SessionRow, place: string | undefined, seat: Seat = "row"): RowTools => {
    const key = rowKey(row.path, place);
    const owner = row.verified && source.peers.length > 1 ? tag : undefined;
    const hasNoOwnLines = !!row.verified && !row.verified.problem && row.status === "modified" && row.verified.added_total + row.verified.removed_total === 0;
    const input = place === undefined
      ? menuInputOf(local.entries, { path: row.path, status: row.status, hidden: hidden.get(row.path), owner, hasNoOwnLines })
      : { ...menuInputOf([], { path: row.path }), isElsewhere: true };
    const staged = local.entries.find(({ side, path }) => side === "staged" && path === row.path);
    const isAsked = place === undefined && asked?.path === row.path && asked.seat === seat;
    const ignore = () => (local.entries.some((entry) => entry.path === row.path && isUntracked(entry)) ? void local.ignore([row.path]) : setAsked({ path: row.path, action: "untrack", seat }));
    const own = {
      "open-changes": () => onOpen(key),
      stage: () => void apply("stage", row),
      unstage: () => staged && void local.unstage([wholePick(staged)]),
      discard: () => setAsked({ path: row.path, action: "discard", seat }),
      ignore,
    };
    return {
      input,
      isBusy: local.isBusy,
      own,
      onOpenFile: () => { onLeave(); places.onOpenFile(worktree, row.path); },
      onMenu: (event) => menu.show(event, row.path, input, own),
      question: isAsked && (asked.action === "untrack"
        ? <Question label="git rm --cached" icon={<EyeOffIcon />} onYes={() => { setAsked(undefined); void local.ignore([row.path]); }} onNo={() => setAsked(undefined)} />
        : <Question label={owner ? t("discardLinesById", { id: sessionNumber(id) }) : t("discardWholeFile")} onYes={() => { setAsked(undefined); void apply("discardPicks", row); }} onNo={() => setAsked(undefined)} />),
    };
  };
  const shared = { rowTools, isSeen, id, source, opened, onOpen, onSession, reasonOf };
  const countsOf = (part: SessionRow[]) => new Map(part.filter(({ path }) => counts.has(path)).map(({ path }) => [path, counts.get(path)]));
  const holdsOpened = (part: SessionRow[], branch?: string) => part.some((row) => rowKey(row.path, branch) === opened);
  const list = groups.map((place, index) => {
    const isDeleted = index > 0 && verified!.elsewhere[index - 1]!.deleted;
    const lines = index > 0 ? lineCounts(place.rows, []) : countsOf(place.rows);
    return <BranchGroup key={place.branch ?? ""} name={place.branch ?? source.branch} isCurrent={index === 0} holdsOpened={holdsOpened(place.rows, place.branch)}
      total={isDeleted ? t("deletedSessionChanges") : place.rows.length > 0 && <Totals rows={place.rows} counts={lines} reasonOf={reasonOf} />}>
      {place.rows.length > 0 && <FileRows {...shared} hidden={index > 0 ? undefined : hidden} branch={place.branch} rows={place.rows} counts={lines} />}
    </BranchGroup>;
  });
  const view = <>
    {menu.view}
    {refused && <p className="lc-problem" role="alert">{refused}</p>}
    {list[0]}
    <AgentTracking source={source} onNewAgent={(tree) => { onLeave(); onNewAgent(tree); }} />
    {guessed.length > 0 && <BranchGroup name={t("byEditTime")} isGuess holdsOpened={holdsOpened(guessed)} total={<Totals rows={guessed} counts={countsOf(guessed)} reasonOf={reasonOf} />}>
      <FileRows {...shared} hidden={hidden} rows={guessed} counts={counts} isGuess />
    </BranchGroup>}
    {isTracked && result === undefined && <p>{t("checkingSessionChanges")}</p>}
    {typeof result === "string" && <p role="alert">{result}</p>}
    {issue && <p role="alert">{issue.message}</p>}
    {(verified || !isTracked) && !issue && !rows.length && <p>{t("noChangesYet")}</p>}
    {!!verified?.missed_total && <p className="ws-missed" data-tip={missedText(verified)}>{t("countEditsNotRecorded", { count: verified.missed_total })}</p>}
    {list.slice(1)}
    {!!verified?.branches_omitted && <p>{t("countMoreOldBranchesOverThe", { count: verified.branches_omitted })}</p>}
    {!!verified?.omitted && <p>{t("countMoreFilesOverTheLog", { count: verified.omitted })}</p>}
    {!!branch?.files_omitted && <p>{t("gitHasCountMoreFilesOver", { count: branch.files_omitted })}</p>}
  </>;
  const isReady = !issue && (result !== undefined || !isTracked);
  return { view, entries, rowTools, isReady, loadGit, guessed: rows.filter((row) => !row.verified).map((row) => row.path) };
}

function BranchGroup({ name, isCurrent = false, isGuess = false, holdsOpened, total, children }: { name: string; isCurrent?: boolean; isGuess?: boolean; holdsOpened: boolean; total: ReactNode; children: ReactNode }) {
  const [isOpen, setOpen] = useState(true);
  useEffect(() => {
    if (holdsOpened) setOpen(true);
  }, [holdsOpened]);
  return <section className="ws-branch" aria-label={isGuess ? name : t("branchBranchSessionChanges", { branch: name })}>
    <button type="button" className="ws-branch-head" aria-expanded={isOpen} disabled={!children} onClick={() => setOpen(!isOpen)}>
      <ChevronDownIcon />
      {isGuess ? <GuessMark tip={t("authorNotVerified")} /> : <span role="img" aria-label={isCurrent ? t("currentBranch") : t("otherBranch")} data-tip={isCurrent ? t("currentBranch") : t("otherBranch")} data-current={isCurrent || undefined}><BranchIcon /></span>}
      <strong data-tip-overflow="">{name}</strong>
      <i />{total}
    </button>
    {isOpen && children}
  </section>;
}

type Seat = "row" | "head";

export interface RowTools {
  input: FileMenuInput;
  isBusy: boolean;
  own: Record<"open-changes" | "stage" | "unstage" | "discard" | "ignore", () => void>;
  onOpenFile: () => void;
  onMenu: (event: MouseEvent) => void;
  question: ReactNode;
}

interface RowsProps {
  rows: SessionRow[];
  counts: Map<string, Counts | undefined>;
  reasonOf: (row: SessionRow) => string;
}

function Totals({ rows, counts, reasonOf }: RowsProps) {
  const missing = rows.find((row) => counts.has(row.path) && !counts.get(row.path));
  const uncounted = rows.filter((row) => !counts.has(row.path)).map((row) => row.path);
  return <span className="ws-file-totals" data-tip={uncounted.length > 0 ? t("linesNotCountedFiles", { files: uncounted.join(", ") }) : undefined}>
    <span>{t("countFiles", { count: rows.length })}</span>
    <RowCounts counts={sumCounts(counts)} reason={missing && missing.path + ": " + reasonOf(missing)} />
  </span>;
}

function FileRows({ rowTools, hidden, isGuess = false, isSeen, id, source, branch, rows, counts, opened, onOpen, onSession, reasonOf }: RowsProps & { rowTools: (row: SessionRow, branch: string | undefined) => RowTools; hidden?: Map<string, OmittedFile>; isGuess?: boolean; isSeen: (key: string, row: SessionRow) => boolean; id: number; source: DiffSource; branch?: string; opened?: string; onOpen: (key: string) => void; onSession: (id: number) => void }) {
  return <div className="rv-files"><ul>{rows.map((row) => {
    const { input, isBusy, own, onOpenFile, onMenu, question } = rowTools(row, branch);
    const key = rowKey(row.path, branch);
    const whose = input.owner ? t("byOwner", { owner: input.owner }) : "";
    return <li key={row.path} className="rv-file ws-row lc-file" data-change={row.status} aria-current={opened === key || undefined} onClick={() => onOpen(key)} onContextMenu={onMenu}>
      <button type="button" data-tip={row.path} aria-haspopup="dialog"><FileIcon path={row.path} status={row.status} /><PathName path={row.path} /></button>
      {question || <>
        {!input.isElsewhere && <span className="lc-actions" onClick={(event) => event.stopPropagation()}>
          {!input.isDeleted && !input.isHidden && <IconButton label={`Open File ${row.path}`} onClick={onOpenFile}><OpenFileIcon /></IconButton>}
          {input.canDiscard && <IconButton isDanger label={`Discard Changes${whose}`} disabled={isBusy} onClick={own.discard}><TrashIcon /></IconButton>}
          {input.canStage ? <IconButton label={`Stage Changes${whose}`} disabled={isBusy} onClick={own.stage}><PlusIcon /></IconButton>
            : input.canUnstage && <IconButton label="Unstage Changes" disabled={isBusy} onClick={own.unstage}><MinusIcon /></IconButton>}
        </span>}
        {isSeen(key, row) && <span className="ws-seen" role="img" aria-label={t("viewed")} data-tip={t("viewed")}><CheckIcon /></span>}
        <SharedMark sessions={sharedWith(id, row, source.peers)} onSession={onSession} />
        {!isGuess && <GuessMark tip={guessOf(row, source)} />}
        {unreadable(row, hidden?.get(row.path)) ? <OmittedMark item={{ ...hidden!.get(row.path)!, status: row.status }} /> : <>
          <RowCounts counts={counts.get(row.path)} reason={reasonOf(row)} />
          <StatusLetter file={{status: row.status, old_path: null}} />
        </>}
      </>}
    </li>;
  })}</ul></div>;
}

function useGitFiles(loadGit: GitRead, paths: string) {
  const [files, setFiles] = useState<Pick<DiffReport, "files" | "omitted"> | string>();
  useEffect(() => {
    if (paths === "[]") return;
    let cancelled = false;
    loadGit().then(({ data }) => {
      if (cancelled) return;
      const complete = data.mode === "since_start" && !data.fallback_reason && !data.report.truncated && !data.report.redacted_lines;
      setFiles(complete ? data.report : t("notEnoughDataToCompareWith"));
    }).catch((error) => { if (!cancelled) setFiles(failureReason(error)); });
    return () => { cancelled = true; };
  }, [loadGit, paths]);
  return files;
}

const problemText = (problem: string | null) => problem === "Limit" ? t("fileExceedsTheDisplayLimit") : t("cannotVerifyTheCurrentVersion");

function RowCounts({ counts, reason = t("notEnoughData") }: { counts?: Counts; reason?: string }) {
  return counts ? <LineCounts {...counts} /> : <span className="ws-no-counts" role="img" aria-label={reason} data-tip={reason}>—</span>;
}

function GuessMark({ tip }: { tip?: string }) {
  return tip ? <span className="ws-guess" role="img" aria-label={tip} data-tip={tip} /> : null;
}

function SharedMark({ sessions, onSession }: { sessions: { id: number; name: string }[]; onSession: (id: number) => void }) {
  if (sessions.length === 0) return null;
  const label = t("alsoEditedBySessions", { sessions: sessions.map(({ name }) => name).join(", ") });
  const mark = <><AgentIcon />{sessions.length}</>;
  return <span className="ws-coedit" onClick={(event) => event.stopPropagation()}>
    {sessions.length === 1
      ? <button type="button" aria-label={label} data-tip={label} onClick={() => onSession(sessions[0]!.id)}>{mark}</button>
      : <MenuButton label={label} tip={label} className="" align="end" items={sessions.map(({ id, name }) => ({ id: String(id), icon: <AgentIcon />, label: name }))} onPick={(id) => onSession(Number(id))}>{mark}</MenuButton>}
  </span>;
}
