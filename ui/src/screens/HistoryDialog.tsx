import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { createPortal } from "react-dom";
import { copyText } from "../clipboard";
import { commitGraph } from "../commitGraph";
import type { GraphRow } from "../commitGraph";
import { failureReason, readCommit, readCommitAgents, readHistory } from "../core";
import type { Commit, CommitAgents, GitAction } from "../core";
import { isImage } from "../diffKinds";
import { omittedTip } from "../omitted";
import { count, exactTime, shortAge } from "../format";
import { BranchIcon, Button, CheckIcon, ChevronDownIcon, ClockIcon, CloseIcon, CopyIcon, DiffView, IconButton, InlineIcon, PlusIcon, SegmentedControl, SplitIcon, UndoIcon, WrapIcon } from "../kit";
import type { DiffMode } from "../kit";
import type { Peer } from "../sessionDiff";
import { Agents } from "./Agents";
import { ImageDiff } from "./ImageDiff";
import { Question } from "./Question";
import { LineCounts, OmittedMark, PathName, StatusLetter } from "./ReviewFiles";
import { toReviewFile } from "./reviewFile";
import { useAnswer } from "./useReview";
import { foldsOf, useExpansions } from "./useExpansions";
import type { Expansions } from "./useExpansions";
import { useHiddenFiles } from "./useHiddenFiles";
import { CheckMark } from "./PullParts";
import type { LocalChangesState } from "./useLocalChanges";
import { useCommitChecks } from "./usePullWatch";
import "./gitDialog.css";
import "./historyDialog.css";
import { t } from "../language";

const PAGE = 100;
const MAX = 2000;
const LANE = 10;
const ROW = 46;
const MAX_LANES = 8;
const LABELS = { comment: "", get redacted() { return t("redacted"); }, get redactedReason() { return t("mayContainSecrets"); } };
const NO_CARDS = new Map();

interface Props {
  state: LocalChangesState;
  agents?: Peer[];
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  onAct?: (action: GitAction) => void;
  onClose: () => void;
  start?: { path: string; commit: Commit };
}

export function HistoryDialog({ state, agents = [], mode, onMode, onAct, onClose, start }: Props) {
  const { worktree, data } = state;
  const dialog = useRef<HTMLDialogElement>(null);
  const [scope, setScope] = useState<"here" | "all">("here");
  const [path, setPath] = useState(start?.path);
  const [limit, setLimit] = useState(PAGE);
  const [picked, setPicked] = useState(start?.commit.id);
  const ask = useCallback(() => readHistory(worktree, path ?? null, limit, scope === "all"), [worktree, path, limit, scope, data?.head]);
  const found = useAnswer(ask);
  const [kept, setKept] = useState<{ commits: Commit[]; has_more: boolean }>();
  if (found.data && found.data !== kept) setKept(found.data);
  const commits = kept?.commits ?? [];
  const { value: states, failure } = useCommitChecks(state, commits);
  const ids = commits.map(({ id }) => id).join(" ");
  const credits = useAnswer(useCallback(() => readCommitAgents(worktree, ids ? ids.split(" ") : []), [worktree, ids]));
  const credit = useMemo(() => new Map(credits.data?.map((item) => [item.commit, item])), [credits.data]);
  const graph = useMemo(() => (path ? undefined : commitGraph(commits)), [commits, path]);
  const width = Math.max(0, ...(graph ?? []).map((row) => row.width));
  const listed = commits.findIndex(({ id }) => id === picked);
  const isAway = listed < 0 && picked !== undefined && picked === start?.commit.id;
  const at = Math.max(isAway ? -1 : 0, listed);
  const commit = isAway ? start?.commit : commits[at];

  useEffect(() => {
    const element = dialog.current!;
    element.showModal();
    return () => element.close();
  }, []);
  const onKeyDown = (event: KeyboardEvent) => {
    event.stopPropagation();
    const delta = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    const next = delta && commits[at + delta];
    if (!next || !(event.target as Element).closest(".hd-list")) return;
    event.preventDefault();
    setPicked(next.id);
    requestAnimationFrame(() => dialog.current?.querySelector<HTMLElement>(".hd-commit[aria-current]")?.focus());
  };
  return createPortal(
    <dialog ref={dialog} className="sd-dialog hd-dialog" aria-label={t("commitHistory")} onCancel={(event) => { event.preventDefault(); onClose(); }} onKeyDown={onKeyDown} onClick={(event) => event.target === event.currentTarget && onClose()}>
      <div className="sd-frame">
        <header className="sd-head">
          <ClockIcon />
          <strong>{t("history")}</strong>
          <span className="sd-branch"><BranchIcon /><b>{data?.branch ?? t("detachedHead")}</b></span>
          {path && <span className="hd-path"><PathName path={path} /><IconButton label={t("clearFileFilter")} onClick={() => setPath(undefined)}><CloseIcon /></IconButton></span>}
          <i />
          {failure !== undefined && <small className="hd-ci" role="img" aria-label={failureReason(failure)} data-tip={failureReason(failure)}>CI —</small>}
          <SegmentedControl label={t("scope")} value={scope} onChange={(next) => { setScope(next); setLimit(PAGE); }} options={[{ value: "here", label: t("thisBranch") }, { value: "all", label: t("allBranches") }]} />
          <IconButton label={mode === "inline" ? t("splitView") : t("unifiedView")} onClick={() => onMode(mode === "inline" ? "split" : "inline")}>{mode === "inline" ? <SplitIcon /> : <InlineIcon />}</IconButton>
          <IconButton label={t("close")} shortcut="Esc" onClick={onClose}><CloseIcon /></IconButton>
        </header>
        <nav className="sd-list hd-list" aria-label="Commit" aria-busy={found.isBusy}>
          {(found.failure ?? credits.failure) && <p className="lc-problem" role="alert">{failureReason(found.failure ?? credits.failure)}</p>}
          {commits.map((item, index) => (
            <button key={item.id} type="button" className="hd-commit" aria-current={item === commit || undefined} onClick={() => setPicked(item.id)}>
              {graph && <Lanes row={graph[index]!} width={width} />}
              <span>
                <b data-tip-overflow="">{item.subject}</b>
                <small>{item.refs.map((name) => <em key={name}>{name}</em>)}<span>{item.author}</span><time data-tip={exactTime(item.authored_at * 1000)}>{shortAge(item.authored_at * 1000)}</time></small>
              </span>
              <Credit found={credit.get(item.id)} agents={agents} isShort />
              {states?.has(item.id) && <CheckMark state={states.get(item.id)!} />}
            </button>
          ))}
          {kept && commits.length === 0 && <p className="lc-empty">{t("noCommitsYet")}</p>}
          {kept?.has_more && (limit < MAX ? <Button icon={<ChevronDownIcon />} disabled={found.isBusy} onClick={() => setLimit(limit + PAGE)}>{t("showMore")}</Button> : <p className="lc-empty">{t("showingOnlyTheLatestCountCommits", { count: count(MAX) })}</p>)}
        </nav>
        {commit ? <CommitPane key={commit.id} commit={commit} agents={agents} credit={credit.get(commit.id)} state={state} mode={mode} onAct={onAct} onPath={(next) => { setPath(next); setPicked(commit.id); setLimit(PAGE); }} /> : <section className="sd-file" />}
      </div>
    </dialog>,
    document.querySelector(".fl-root") ?? document.body,
  );
}

function Credit({ found, agents, isShort }: { found: CommitAgents | undefined; agents: Peer[]; isShort?: boolean }) {
  if (!found) return null;
  return <span className="hd-agents">{found.is_read ? <Agents ids={found.agents} agents={agents} isShort={isShort} /> : <span role="img" aria-label={t("agentUnknown")} data-tip={t("diffTooLargeToMatchAgents")}>?</span>}</span>;
}

function CommitPane({ commit, agents, credit, state, mode, onAct, onPath }: { commit: Commit; agents: Peer[]; credit: CommitAgents | undefined; state: LocalChangesState; mode: DiffMode; onAct?: (action: GitAction) => void; onPath: (path: string) => void }) {
  const [ignores, setIgnores] = useState(false);
  const [query, setQuery] = useState("");
  const [asked, setAsked] = useState<"cherry_pick" | "revert">();
  const [isCopied, setCopied] = useState(false);
  const { data: shown, failure } = useAnswer(useCallback(() => readCommit(state.worktree, commit.id, ignores), [state.worktree, commit.id, ignores]));
  const [detail, setDetail] = useState(shown);
  if (shown && shown !== detail) setDetail(shown);
  const expansions = useExpansions(state.worktree);
  const parents = detail?.commit.parents ?? commit.parents;
  const base = parents[0];
  const hidden = useHiddenFiles(state.worktree, detail?.diff, { before: base ? { kind: "commit", commit: base } : null, after: { kind: "commit", commit: commit.id }, ignoresWhitespace: ignores }, `${commit.id}:${ignores}`);
  const diff = hidden.report;
  const files = useMemo(() => (diff?.files ?? []).map((file) => toReviewFile(file, expansions.of(file))), [diff, expansions]);
  const isShown = (path: string) => path.toLowerCase().includes(query.trim().toLowerCase());
  const visible = files.filter(({ file }) => isShown(file.path));
  const omitted = (diff?.omitted ?? []).filter((item) => isShown(item.path));
  const sum = (key: "added" | "removed") => files.reduce((total, file) => total + file[key], 0);
  const isStuck = state.isBusy || !state.data || !!state.data.pending || state.data.conflicts.length > 0;
  const body = detail?.message.split("\n").slice(1).join("\n").trim();
  const copy = () => void copyText(commit.id).then(() => setCopied(true));
  return (
    <section className="sd-file" aria-label={commit.subject}>
      <header className="hd-head">
        <div>
          <strong>{commit.subject}</strong>
          <small><span>{commit.author}</span><time>{exactTime(commit.authored_at * 1000)}</time><button type="button" aria-label={t("copyCommitHash")} data-tip={commit.id} onClick={copy}><code>{commit.id.slice(0, 7)}</code>{isCopied ? <CheckIcon /> : <CopyIcon />}</button><Credit found={credit} agents={agents} /></small>
        </div>
        {!onAct ? null : asked ? <Question label={asked === "revert" ? "Revert" : "Cherry-pick"} icon={asked === "revert" ? <UndoIcon /> : <PlusIcon />} onYes={() => onAct({ kind: asked, commit: commit.id })} onNo={() => setAsked(undefined)} /> : <>
          <Button icon={<PlusIcon />} disabled={isStuck} data-tip={t("applyThisCommitToBranch", { branch: state.data?.branch ?? "HEAD" })} onClick={() => setAsked("cherry_pick")}>Cherry-pick</Button>
          <Button icon={<UndoIcon />} disabled={isStuck} data-tip={t("createACommitThatUndoesThis")} onClick={() => setAsked("revert")}>Revert</Button>
        </>}
      </header>
      {body && <pre className="hd-message">{body}</pre>}
      <div className="hd-tools">
        <input aria-label={t("filterFiles")} placeholder={t("filterFiles")} spellCheck={false} value={query} onChange={(event) => setQuery(event.target.value)} />
        <span role="status">{diff ? t("shownTotalFiles", { shown: count(visible.length + omitted.length), total: count(files.length + diff.omitted.length) }) : t("readingHistoryDialog")}</span>
        <LineCounts added={sum("added")} removed={sum("removed")} />
        {parents.length > 1 && <span data-tip={t("comparedWithTheFirstParentOnly")}>Merge</span>}
        {diff?.truncated && <span className="rv-warn">{t("cutAt1Mb")}</span>}
        <i />
        <IconButton label={t("ignoreWhitespace")} aria-pressed={ignores} onClick={() => setIgnores(!ignores)}><WrapIcon /></IconButton>
      </div>
      {(failure || expansions.problem || hidden.problem) && <p className="lc-problem" role="alert">{failure ? failureReason(failure) : (expansions.problem ?? hidden.problem)}</p>}
      <div className="fl-code rv-stack sd-code" tabIndex={0} role="region" aria-label="Diff" aria-busy={!detail}>
        {visible.map((file) => <CommitFile key={file.file.path} review={file} commit={commit.id} expansions={expansions} mode={mode} onPath={onPath} />)}
        {omitted.map((item) => isImage(item) ? <CommitImage key={item.path} path={item.path} worktree={state.worktree} commit={commit.id} parent={parents[0]} mode={mode} onPath={onPath} /> :
          <div key={item.path} className="hd-file">
            {hidden.waiting.includes(item) ? <button type="button" aria-expanded={false} aria-busy={hidden.isLoading(item.path)} data-tip={omittedTip(item)} onClick={() => hidden.load(item.path)}><ChevronDownIcon /><PathName path={item.path} /></button> : <PathName path={item.path} />}
            <i /><OmittedMark item={item} />
          </div>)}
      </div>
    </section>
  );
}

function CommitImage({ path, worktree, commit, parent, mode, onPath }: { path: string; worktree: string; commit: string; parent: string | undefined; mode: DiffMode; onPath: (path: string) => void }) {
  const [isOpen, setOpen] = useState(true);
  return (
    <section aria-label={path}>
      <div className="hd-file">
        <button type="button" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}><ChevronDownIcon /><PathName path={path} /></button>
        <i />
        <IconButton label={t("historyOfPath", { path })} onClick={() => onPath(path)}><ClockIcon /></IconButton>
      </div>
      {isOpen && <ImageDiff worktree={worktree} path={path} before={parent ? { kind: "commit", commit: parent } : null} after={{ kind: "commit", commit }} isSplit={mode === "split"} />}
    </section>
  );
}

function CommitFile({ review, commit, expansions, mode, onPath }: { review: ReturnType<typeof toReviewFile>; commit: string; expansions: Expansions; mode: DiffMode; onPath: (path: string) => void }) {
  const [isOpen, setOpen] = useState(true);
  const { file, rows, headers, added, removed } = review;
  return (
    <section aria-label={file.path}>
      <div className="hd-file">
        <button type="button" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}><ChevronDownIcon /><StatusLetter file={file} /><PathName path={file.path} /></button>
        <i />
        <LineCounts added={added} removed={removed} />
        <IconButton label={t("historyOfPath", { path: file.path })} onClick={() => onPath(file.path)}><ClockIcon /></IconButton>
      </div>
      {isOpen && rows.length > 0 && <div className="sd-body"><DiffView rows={rows} headers={headers} mode={mode} labels={LABELS} cards={NO_CARDS} folds={foldsOf(review, { kind: "commit", commit }, expansions)} span={undefined} onPick={() => undefined} /></div>}
    </section>
  );
}

function Lanes({ row, width }: { row: GraphRow; width: number }) {
  const x = (lane: number) => LANE / 2 + 2 + Math.min(lane, MAX_LANES - 1) * LANE;
  const middle = ROW / 2;
  const tone = (lane: number) => `var(--fl-tree-${(lane % 6) + 1})`;
  const line = ({ from, to, part }: GraphRow["edges"][number]) => {
    const [start, end] = part === "through" ? [0, ROW] : part === "top" ? [0, middle] : [middle, ROW];
    const bend = (start + end) / 2;
    return `M${x(from)} ${start}C${x(from)} ${bend} ${x(to)} ${bend} ${x(to)} ${end}`;
  };
  return (
    <svg className="hd-lanes" width={Math.min(width, MAX_LANES) * LANE + 4} height={ROW} aria-hidden="true">
      {row.edges.map((edge, index) => <path key={index} d={line(edge)} stroke={tone(edge.part === "top" ? edge.from : edge.to)} />)}
      <circle cx={x(row.lane)} cy={middle} r="3.5" fill={tone(row.lane)} />
    </svg>
  );
}
