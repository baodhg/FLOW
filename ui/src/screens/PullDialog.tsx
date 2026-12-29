import { useCallback, useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { createPullRequest, failureReason, mergePullRequest, openPullRequest, readPullRequest } from "../core";
import type { Check, MergeMethod, PullRequest, PullRequests } from "../core";
import { count } from "../format";
import { BranchIcon, Button, ChevronDownIcon, CloseIcon, CommitIcon, IconButton, ListIcon, MenuButton, MergeIcon, OpenFileIcon, PullRequestIcon, RefreshIcon, SendIcon } from "../kit";
import type { AgentRequest, ContextAttachment } from "../agentWorkflow";
import { hasLog, logContext } from "../checkLog";
import { BLOCK_LABELS, METHOD_LABELS, STATE_LABELS, VERDICT_LABELS, byWorkflow, checkProgress, createBlocker, draftOf, isUnfinished, mergeBlocker, mergeWarnings, phaseOf } from "../pullRequest";
import { Question } from "./Question";
import { LineCounts } from "./ReviewFiles";
import { CheckLog } from "./CheckLog";
import { CheckMark, PhaseMark, Progress, Took } from "./PullParts";
import { PullTalk } from "./PullTalk";
import { keepPull, usePullWatch } from "./usePullWatch";
import type { LocalChangesState } from "./useLocalChanges";
import "./gitDialog.css";
import "./pullDialog.css";
import { pushPlace, sendTo } from "../gitBranches";
import { t } from "../language";

const drafts = new Map<string, { title: string; body: string }>();

export function PullDialog({ state, path, place, onCompose, onClose }: { state: LocalChangesState; path: string; place: string; onCompose: (request: AgentRequest) => void; onClose: () => void }) {
  const { worktree, data } = state;
  const dialog = useRef<HTMLDialogElement>(null);
  const [found, setFound] = useState<PullRequests>();
  const [problem, setProblem] = useState<string>();
  const [doing, setDoing] = useState<string>();
  const [isNew, setNew] = useState(false);
  const run = useCallback(async (label: string, action?: () => Promise<unknown>) => {
    setDoing(label);
    setProblem(undefined);
    try {
      await action?.();
      const next = await readPullRequest(worktree);
      setFound(next);
      keepPull(worktree, next);
      return true;
    } catch (error) {
      setProblem(failureReason(error));
      return false;
    } finally {
      setDoing(undefined);
    }
  }, [worktree]);
  useEffect(() => {
    const element = dialog.current!;
    element.showModal();
    void run(t("readingHistoryDialog"));
    return () => element.close();
  }, [run]);
  const watched = usePullWatch(state).value;
  useEffect(() => {
    if (watched) setFound(watched);
  }, [watched]);
  const pull = isNew ? null : found?.latest;
  const [logPage, setLogPage] = useState<string>();
  const logged = pull?.checks.find((check) => hasLog(check) && check.page === logPage);
  const isBusy = !!doing || state.isBusy;
  const openPage = (number: number, check?: Check) => void openPullRequest(worktree, number, check ? { page: check.page } : null).catch((error: unknown) => setProblem(failureReason(error)));
  const assign = (context: ContextAttachment) => {
    onClose();
    onCompose({ worktree: path, instruction: "", attachments: [context] });
  };
  return createPortal(
    <dialog ref={dialog} className="sd-dialog pr-dialog" aria-label="Pull request" onCancel={(event) => { event.preventDefault(); onClose(); }} onKeyDown={(event) => event.stopPropagation()} onClick={(event) => event.target === event.currentTarget && onClose()}>
      <div className="sd-frame">
        <header className="sd-head">
          {pull ? <PhaseMark pull={pull} /> : <PullRequestIcon />}
          <strong>{pull ? `#${pull.number}` : "Pull request"}</strong>
          <span className="sd-branch"><BranchIcon /><b>{found?.branch ?? data?.branch}</b></span>
          <code className="pr-place">{found?.place ?? place}</code>
          <i />
          {doing && <small role="status">{doing}</small>}
          {pull && <IconButton label={t("openOnGithub")} onClick={() => openPage(pull.number)}><OpenFileIcon /></IconButton>}
          <IconButton label={t("reload")} disabled={isBusy} onClick={() => void run(t("readingHistoryDialog"))}><RefreshIcon /></IconButton>
          <IconButton label={t("close")} shortcut="Esc" onClick={onClose}><CloseIcon /></IconButton>
        </header>
        <nav className="sd-list pr-list" aria-label={pull ? t("checks") : t("commits")}>
          {pull && <Checks key={pull.number} pull={pull} logged={logged} onLog={setLogPage} onOpenPage={(check) => openPage(pull.number, check)} />}
          {found && !pull && <Subjects subjects={found.subjects} />}
        </nav>
        <section className="sd-file" aria-label={t("message")} aria-busy={isBusy}>
          {problem && <p className="lc-problem" role="alert">{problem}</p>}
          {pull && <Shown key={`${pull.number}:${pull.head}`} pull={pull} methods={found!.methods} local={data?.head} isBusy={isBusy} onNew={() => setNew(true)} log={logged && <CheckLog key={logged.page} worktree={worktree} check={logged} onAssign={(log) => assign(logContext(path, logged, pull.head, log))} onOpenPage={() => openPage(pull.number, logged)} onClose={() => setLogPage(undefined)} />}
            onMerge={(method) => void run(t("merging"), () => mergePullRequest(worktree, pull.number, pull.head, method)).then(state.reload)} />}
          {found && !pull && <CreateForm key={found.branch} found={found} state={state} isBusy={isBusy} onCreate={(wanted) => void run(t("creatingPr"), () => createPullRequest(worktree, wanted)).then((isDone) => {
            if (!isDone) return;
            drafts.delete(draftKey(worktree, found.branch));
            setNew(false);
          })} />}
        </section>
      </div>
    </dialog>,
    document.querySelector(".fl-root") ?? document.body,
  );
}

const draftKey = (worktree: string, branch: string) => JSON.stringify([worktree, branch]);

function Subjects({ subjects }: { subjects: string[] }) {
  return <>
    <div className="lc-title"><b>{t("commits")}</b><em>{count(subjects.length)}</em></div>
    <ul>{subjects.map((subject, index) => <li key={index} className="pr-check"><CommitIcon /><b data-tip-overflow="">{subject}</b></li>)}</ul>
  </>;
}

function Checks({ pull, logged, onLog, onOpenPage }: { pull: PullRequest; logged: Check | undefined; onLog: (page: string) => void; onOpenPage: (check: Check) => void }) {
  const running = pull.checks.filter(isUnfinished).length;
  const settled = checkProgress(pull.checks)?.state;
  return <>
    <div className="lc-title">
      {running > 0 ? <span className="pr-ring" role="img" aria-label={t("countChecksRunning", { count: count(running) })} data-tip={t("countChecksRunning", { count: count(running) })} /> : settled && <CheckMark state={settled} />}
      <b>{t("checks")}</b><em>{count(pull.checks.length)}</em>
    </div>
    {pull.checks.length === 0 && <p className="lc-empty">{t("noChecks")}</p>}
    {byWorkflow(pull.checks).map(({ workflow, checks }) => (
      <section key={workflow ?? ""} aria-label={workflow ?? t("otherChecks")}>
        {workflow && <h4 className="pr-workflow" data-tip-overflow="">{workflow}</h4>}
        <ul>{checks.map((check, index) => <Job key={`${check.name}:${index}`} check={check} isLogged={check === logged} onLog={onLog} onOpenPage={() => onOpenPage(check)} />)}</ul>
      </section>
    ))}
  </>;
}

function Job({ check, isLogged, onLog, onOpenPage }: { check: Check; isLogged: boolean; onLog: (page: string) => void; onOpenPage: () => void }) {
  const [chosen, setChosen] = useState<boolean>();
  const hasSteps = check.steps.length > 0;
  const isOpen = hasSteps && (chosen ?? (check.state === "failed" || check.state === "running"));
  return (
    <li className="pr-job">
      <div className="pr-check">
        <CheckMark state={check.state} />
        {hasSteps ? <button type="button" aria-expanded={isOpen} data-tip-overflow="" onClick={() => setChosen(!isOpen)}>{check.name}</button> : <b data-tip-overflow="">{check.name}</b>}
        <Took run={check} />
        {hasLog(check) && <IconButton label={t("viewLogOfCheck", { check: check.name })} aria-pressed={isLogged} onClick={() => onLog(check.page)}><ListIcon /></IconButton>}
        {check.page && <IconButton label={t("openCheckOnGithub", { check: check.name })} onClick={onOpenPage}><OpenFileIcon /></IconButton>}
      </div>
      {isOpen && <ol className="pr-steps">
        {check.steps.map((step, index) => <li key={index}><CheckMark state={step.state} /><b data-tip-overflow="">{step.name}</b><Took run={step} /></li>)}
        {check.steps_omitted > 0 && <li><b>{t("countMoreSteps", { count: count(check.steps_omitted) })}</b></li>}
      </ol>}
    </li>
  );
}

function Shown({ pull, methods, local, isBusy, log, onNew, onMerge }: { pull: PullRequest; methods: MergeMethod[]; local: string | null | undefined; isBusy: boolean; log: ReactNode; onNew: () => void; onMerge: (method: MergeMethod) => void }) {
  const [chosen, setChosen] = useState<MergeMethod>();
  const [isAsking, setAsking] = useState(false);
  const method = chosen ?? methods[0];
  const blocker = mergeBlocker(pull) ?? (method ? undefined : t("repoAllowsNoMergeMethod"));
  const warnings = mergeWarnings(pull, local);
  const isOpen = pull.state === "open";
  const isStale = isOpen && !!local && local !== pull.head;
  return <>
    <header className="hd-head">
      <div>
        <strong>{pull.title}</strong>
        <small><span className="pr-state" data-state={phaseOf(pull)}>{STATE_LABELS[phaseOf(pull)]}</span>
          <Progress pull={pull} />
          {isOpen && pull.review && VERDICT_LABELS[pull.review] && <span className="pr-state" data-state={pull.review}>{VERDICT_LABELS[pull.review]}</span>}
          {isOpen && !pull.is_draft && BLOCK_LABELS[pull.merge_state] && <span className="pr-state" data-state={pull.merge_state} data-tip={blocker}>{BLOCK_LABELS[pull.merge_state]}</span>}
          {isStale && <span className="pr-state" data-tip={t("localCommitDiffersFromThePrPullDialog")}>{t("differsFromLocal")}</span>}
          <span>→ {pull.base}</span><span>{t("countFiles", { count: count(pull.changed_files) })}</span><LineCounts added={pull.added} removed={pull.removed} /></small>
      </div>
      {pull.state !== "open" ? <Button icon={<PullRequestIcon />} disabled={isBusy} onClick={onNew}>{t("newPr")}</Button> : isAsking ? <Question label={warnings.length > 0 ? t("mergeAnyway") : t("mergeIntoBase", { base: pull.base })} icon={<MergeIcon />} onYes={() => { setAsking(false); if (method) onMerge(method); }} onNo={() => setAsking(false)} /> : <>
        {methods.length > 1 && method && <MenuButton label={t("mergeMethod")} className="fl-scope pr-method" align="end" disabled={isBusy} items={methods.map((id) => ({ id, icon: <MergeIcon />, label: METHOD_LABELS[id], checked: id === method }))} onPick={(id) => setChosen(id as MergeMethod)}><b>{METHOD_LABELS[method]}</b><ChevronDownIcon /></MenuButton>}
        <Button variant="primary" icon={<MergeIcon />} disabled={isBusy || !!blocker} data-tip={blocker ?? [method && METHOD_LABELS[method], ...warnings].filter(Boolean).join("\n")} onClick={() => setAsking(true)}>Merge</Button>
      </>}
    </header>
    {log ?? <PullTalk pull={pull} />}
  </>;
}

function CreateForm({ found, state, isBusy, onCreate }: { found: PullRequests; state: LocalChangesState; isBusy: boolean; onCreate: (wanted: { branch: string; base: string; title: string; body: string; is_draft: boolean }) => void }) {
  const key = draftKey(state.worktree, found.branch);
  const [edited, setEdited] = useState(() => drafts.get(key));
  const text = edited ?? draftOf(found);
  const [base, setBase] = useState(found.default_base ?? "main");
  const change = (part: Partial<typeof text>) => {
    const next = { ...text, ...part };
    drafts.set(key, next);
    setEdited(next);
  };
  const { data, branches } = state;
  const blocker = createBlocker(data, found, text.title);
  const needsPush = data?.branch === found.branch && found.branch !== found.default_base && (!data.upstream || data.ahead > 0);
  const prefix = `${branches?.push_target?.remote ?? "origin"}/`;
  const bases = [...new Set([found.default_base, ...(branches?.remote ?? []).filter(({ name }) => name.startsWith(prefix)).map(({ name }) => name.slice(prefix.length))])].filter((name) => name !== null && name !== found.branch) as string[];
  const create = (is_draft: boolean) => onCreate({ branch: found.branch, base, title: text.title, body: text.body, is_draft });
  return (
    <form className="pr-form" onSubmit={(event) => { event.preventDefault(); if (!blocker && !isBusy) create(false); }}>
      <input autoFocus aria-label={t("prTitle")} placeholder={t("title")} value={text.title} onChange={(event) => change({ title: event.target.value })} />
      <textarea aria-label={t("prDescription")} placeholder={t("description")} value={text.body} onChange={(event) => change({ body: event.target.value })} />
      {state.problem && <p className="lc-problem" role="alert">{state.problem}</p>}
      <div>
        <MenuButton label={t("baseBranch")} className="fl-scope pr-base" disabled={isBusy} items={bases.map((id) => ({ id, icon: <BranchIcon />, label: id, checked: id === base }))} onPick={setBase}><BranchIcon /><b>→ {base}</b><ChevronDownIcon /></MenuButton>
        <i />
        {needsPush ? <Button variant="primary" icon={<SendIcon />} disabled={isBusy} onClick={() => void state.act(sendTo("push", branches))}>Push {found.branch} → {branches?.push_target ? pushPlace(branches.push_target) : found.place}</Button> : <>
          <Button disabled={isBusy || !!blocker} data-tip={blocker} icon={<PullRequestIcon />} onClick={() => create(true)}>{t("createAsDraft")}</Button>
          <Button type="submit" variant="primary" disabled={isBusy || !!blocker} data-tip={blocker} icon={<PullRequestIcon />}>{t("createPr")}</Button>
        </>}
      </div>
    </form>
  );
}
