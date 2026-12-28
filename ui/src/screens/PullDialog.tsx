import { useCallback, useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { createPullRequest, failureReason, mergePullRequest, openPullRequest, readPullRequest } from "../core";
import type { Check, CheckState, CheckStep, MergeMethod, PullNote, PullRequest, PullRequests } from "../core";
import { count, exactTime, shortAge } from "../format";
import { BranchIcon, Button, CheckIcon, ChevronDownIcon, CloseIcon, CommitIcon, IconButton, MenuButton, MergeIcon, MinusIcon, OpenFileIcon, PullClosedIcon, PullDraftIcon, PullRequestIcon, RefreshIcon, SendIcon, StopIcon } from "../kit";
import { BLOCK_LABELS, CHECK_LABELS, METHOD_LABELS, STATE_LABELS, VERDICT_LABELS, byWorkflow, checkProgress, createBlocker, draftOf, mergeBlocker, mergeWarnings, phaseOf, secondsOf, sortChecks } from "../pullRequest";
import type { PullPhase } from "../pullRequest";
import { Question } from "./LocalChanges";
import { LineCounts } from "./ReviewFiles";
import type { LocalChangesState } from "./useLocalChanges";
import "./sessionDiffDialog.css";
import "./pullDialog.css";

const CHECK_ICONS: Record<CheckState, ReactNode> = { failed: <CloseIcon />, running: <i className="pr-dot" />, cancelled: <StopIcon />, passed: <CheckIcon />, skipped: <MinusIcon /> };
const PHASE_ICONS: Record<PullPhase, ReactNode> = { draft: <PullDraftIcon />, open: <PullRequestIcon />, merged: <MergeIcon />, closed: <PullClosedIcon /> };
const drafts = new Map<string, { title: string; body: string }>();

export function PullDialog({ state, place, onClose }: { state: LocalChangesState; place: string; onClose: () => void }) {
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
      setFound(await readPullRequest(worktree));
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
    void run("Đang đọc");
    return () => element.close();
  }, [run]);
  const pull = isNew ? null : found?.latest;
  const isBusy = !!doing || state.isBusy;
  const openPage = (number: number, check?: Check) => void openPullRequest(worktree, number, check ? { page: check.page } : null).catch((error: unknown) => setProblem(failureReason(error)));
  return createPortal(
    <dialog ref={dialog} className="sd-dialog pr-dialog" aria-label="Pull request" onCancel={(event) => { event.preventDefault(); onClose(); }} onKeyDown={(event) => event.stopPropagation()} onClick={(event) => event.target === event.currentTarget && onClose()}>
      <div className="sd-frame">
        <header className="sd-head">
          {pull ? <span className="pr-icon" role="img" data-state={phaseOf(pull)} aria-label={STATE_LABELS[phaseOf(pull)]} data-tip={STATE_LABELS[phaseOf(pull)]}>{PHASE_ICONS[phaseOf(pull)]}</span> : <PullRequestIcon />}
          <strong>{pull ? `#${pull.number}` : "Pull request"}</strong>
          <span className="sd-branch"><BranchIcon /><b>{found?.branch ?? data?.branch}</b></span>
          <code className="pr-place">{found?.place ?? place}</code>
          <i />
          {doing && <small role="status">{doing}</small>}
          {pull && <IconButton label="Mở trên GitHub" onClick={() => openPage(pull.number)}><OpenFileIcon /></IconButton>}
          <IconButton label="Đọc lại" disabled={isBusy} onClick={() => void run("Đang đọc")}><RefreshIcon /></IconButton>
          <IconButton label="Đóng" shortcut="Esc" onClick={onClose}><CloseIcon /></IconButton>
        </header>
        <nav className="sd-list pr-list" aria-label={pull ? "Check" : "Commit"}>
          {pull && <Checks key={pull.number} pull={pull} onOpenPage={(check) => openPage(pull.number, check)} />}
          {found && !pull && <Subjects subjects={found.subjects} />}
        </nav>
        <section className="sd-file" aria-label="Nội dung" aria-busy={isBusy}>
          {problem && <p className="lc-problem" role="alert">{problem}</p>}
          {pull && <Shown pull={pull} methods={found!.methods} local={data?.head} isBusy={isBusy} onNew={() => setNew(true)}
            onMerge={(method) => void run("Đang merge", () => mergePullRequest(worktree, pull.number, pull.head, method)).then(state.reload)} />}
          {found && !pull && <CreateForm key={found.branch} found={found} state={state} isBusy={isBusy} onCreate={(wanted) => void run("Đang tạo PR", () => createPullRequest(worktree, wanted)).then((isDone) => {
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
    <div className="lc-title"><b>Commit</b><em>{count(subjects.length)}</em></div>
    <ul>{subjects.map((subject, index) => <li key={index} className="pr-check"><CommitIcon /><b data-tip-overflow="">{subject}</b></li>)}</ul>
  </>;
}

function Checks({ pull, onOpenPage }: { pull: PullRequest; onOpenPage: (check: Check) => void }) {
  const running = pull.checks.filter(({ state }) => state === "running").length;
  const settled = checkProgress(pull.checks)?.state;
  return <>
    <div className="lc-title">
      {running > 0 ? <span className="pr-ring" role="img" aria-label={`${count(running)} check đang chạy`} data-tip={`${count(running)} check đang chạy`} /> : settled && <CheckMark state={settled} />}
      <b>Check</b><em>{count(pull.checks.length)}</em>
    </div>
    {pull.checks.length === 0 && <p className="lc-empty">Chưa có check</p>}
    {byWorkflow(pull.checks).map(({ workflow, checks }) => (
      <section key={workflow ?? ""} aria-label={workflow ?? "Check khác"}>
        {workflow && <h4 className="pr-workflow" data-tip-overflow="">{workflow}</h4>}
        <ul>{checks.map((check, index) => <Job key={`${check.name}:${index}`} check={check} onOpenPage={() => onOpenPage(check)} />)}</ul>
      </section>
    ))}
  </>;
}

function Job({ check, onOpenPage }: { check: Check; onOpenPage: () => void }) {
  const [chosen, setChosen] = useState<boolean>();
  const hasSteps = check.steps.length > 0;
  const isOpen = hasSteps && (chosen ?? (check.state === "failed" || check.state === "running"));
  return (
    <li className="pr-job">
      <div className="pr-check">
        <CheckMark state={check.state} />
        {hasSteps ? <button type="button" aria-expanded={isOpen} data-tip-overflow="" onClick={() => setChosen(!isOpen)}>{check.name}</button> : <b data-tip-overflow="">{check.name}</b>}
        <Took run={check} />
        {check.page && <IconButton label={`Mở ${check.name} trên GitHub`} onClick={onOpenPage}><OpenFileIcon /></IconButton>}
      </div>
      {isOpen && <ol className="pr-steps">
        {check.steps.map((step, index) => <li key={index}><CheckMark state={step.state} /><b data-tip-overflow="">{step.name}</b><Took run={step} /></li>)}
        {check.steps_omitted > 0 && <li><b>Còn {count(check.steps_omitted)} bước</b></li>}
      </ol>}
    </li>
  );
}

function CheckMark({ state }: { state: CheckState }) {
  return <span className="pr-mark" data-state={state} role="img" aria-label={CHECK_LABELS[state]} data-tip={CHECK_LABELS[state]}>{CHECK_ICONS[state]}</span>;
}

function Took({ run }: { run: CheckStep }) {
  const seconds = secondsOf(run);
  return seconds === undefined ? null : <time>{seconds >= 60 ? `${Math.floor(seconds / 60)}m ${seconds % 60}s` : `${seconds}s`}</time>;
}

function Shown({ pull, methods, local, isBusy, onNew, onMerge }: { pull: PullRequest; methods: MergeMethod[]; local: string | null | undefined; isBusy: boolean; onNew: () => void; onMerge: (method: MergeMethod) => void }) {
  const [chosen, setChosen] = useState<MergeMethod>();
  const [isAsking, setAsking] = useState(false);
  const method = chosen ?? methods[0];
  const blocker = mergeBlocker(pull) ?? (method ? undefined : "Repo không cho merge cách nào");
  const warnings = mergeWarnings(pull, local);
  const progress = checkProgress(pull.checks);
  const isOpen = pull.state === "open";
  const isStale = isOpen && !!local && local !== pull.head;
  return <>
    <header className="hd-head">
      <div>
        <strong>{pull.title}</strong>
        <small><span className="pr-state" data-state={phaseOf(pull)}>{STATE_LABELS[phaseOf(pull)]}</span>
          {progress && <span className="pr-progress" data-tip={sortChecks(pull.checks).map((check) => `${check.name}: ${CHECK_LABELS[check.state]}`).join("\n")}><CheckMark state={progress.state} />{progress.text}</span>}
          {isOpen && pull.review && VERDICT_LABELS[pull.review] && <span className="pr-state" data-state={pull.review}>{VERDICT_LABELS[pull.review]}</span>}
          {isOpen && !pull.is_draft && BLOCK_LABELS[pull.merge_state] && <span className="pr-state" data-state={pull.merge_state} data-tip={blocker}>{BLOCK_LABELS[pull.merge_state]}</span>}
          {isStale && <span className="pr-state" data-tip="Commit tại máy khác commit của PR">Khác bản tại máy</span>}
          <span>→ {pull.base}</span><span>{count(pull.changed_files)} tệp</span><LineCounts added={pull.added} removed={pull.removed} /></small>
      </div>
      {pull.state !== "open" ? <Button icon={<PullRequestIcon />} disabled={isBusy} onClick={onNew}>PR mới</Button> : isAsking ? <Question label={warnings.length > 0 ? "Vẫn merge" : `Merge vào ${pull.base}`} icon={<MergeIcon />} onYes={() => { setAsking(false); if (method) onMerge(method); }} onNo={() => setAsking(false)} /> : <>
        {methods.length > 1 && method && <MenuButton label="Cách merge" className="fl-scope pr-method" align="end" disabled={isBusy} items={methods.map((id) => ({ id, icon: <MergeIcon />, label: METHOD_LABELS[id], checked: id === method }))} onPick={(id) => setChosen(id as MergeMethod)}><b>{METHOD_LABELS[method]}</b><ChevronDownIcon /></MenuButton>}
        <Button variant="primary" icon={<MergeIcon />} disabled={isBusy || !!blocker} data-tip={blocker ?? [method && METHOD_LABELS[method], ...warnings].filter(Boolean).join("\n")} onClick={() => setAsking(true)}>Merge</Button>
      </>}
    </header>
    <div className="pr-body" tabIndex={0} role="region" aria-label="Mô tả và nhận xét">
      {pull.body.trim() && <pre>{pull.body.trim()}</pre>}
      {pull.notes.map((note, index) => <Note key={index} note={note} />)}
      {pull.omitted > 0 && <p className="lc-empty">Còn {count(pull.omitted)} mục cũ chưa hiện</p>}
    </div>
  </>;
}

function Note({ note: { author, written_at, text, verdict, path, line, is_resolved } }: { note: PullNote }) {
  const at = Date.parse(written_at ?? "");
  return (
    <article className="pr-note" data-resolved={is_resolved || undefined}>
      <header>
        <b>{author ?? "Tài khoản đã xoá"}</b>
        {verdict && <span className="pr-state" data-state={verdict}>{VERDICT_LABELS[verdict] ?? verdict}</span>}
        {path && <code data-tip-overflow="">{path}{line !== null && `:${line}`}</code>}
        <i />
        {is_resolved && <small>Đã giải quyết</small>}
        {!Number.isNaN(at) && <time data-tip={exactTime(at)}>{shortAge(at)}</time>}
      </header>
      {text.trim() && <pre>{text.trim()}</pre>}
    </article>
  );
}

function CreateForm({ found, state, isBusy, onCreate }: { found: PullRequests; state: LocalChangesState; isBusy: boolean; onCreate: (wanted: { branch: string; base: string; title: string; body: string; is_draft: boolean }) => void }) {
  const key = draftKey(state.worktree, found.branch);
  const [text, setText] = useState(() => drafts.get(key) ?? draftOf(found));
  const [base, setBase] = useState(found.default_base ?? "main");
  const change = (part: Partial<typeof text>) => {
    const next = { ...text, ...part };
    drafts.set(key, next);
    setText(next);
  };
  const { data, branches } = state;
  const blocker = createBlocker(data, found, text.title);
  const needsPush = data?.branch === found.branch && found.branch !== found.default_base && (!data.upstream || data.ahead > 0);
  const prefix = `${branches?.push_target?.remote ?? "origin"}/`;
  const bases = [...new Set([found.default_base, ...(branches?.remote ?? []).filter((name) => name.startsWith(prefix)).map((name) => name.slice(prefix.length))])].filter((name) => name !== null && name !== found.branch) as string[];
  const create = (is_draft: boolean) => onCreate({ branch: found.branch, base, title: text.title, body: text.body, is_draft });
  return (
    <form className="pr-form" onSubmit={(event) => { event.preventDefault(); if (!blocker && !isBusy) create(false); }}>
      <input autoFocus aria-label="Tiêu đề PR" placeholder="Tiêu đề" value={text.title} onChange={(event) => change({ title: event.target.value })} />
      <textarea aria-label="Mô tả PR" placeholder="Mô tả" value={text.body} onChange={(event) => change({ body: event.target.value })} />
      {state.problem && <p className="lc-problem" role="alert">{state.problem}</p>}
      <div>
        <MenuButton label="Nhánh nhận" className="fl-scope pr-base" disabled={isBusy} items={bases.map((id) => ({ id, icon: <BranchIcon />, label: id, checked: id === base }))} onPick={setBase}><BranchIcon /><b>→ {base}</b><ChevronDownIcon /></MenuButton>
        <i />
        {needsPush ? <Button variant="primary" icon={<SendIcon />} disabled={isBusy} onClick={() => void state.act({ kind: "push" })}>Push → {found.place}</Button> : <>
          <Button disabled={isBusy || !!blocker} data-tip={blocker} icon={<PullRequestIcon />} onClick={() => create(true)}>Tạo bản nháp</Button>
          <Button type="submit" variant="primary" disabled={isBusy || !!blocker} data-tip={blocker} icon={<PullRequestIcon />}>Tạo PR</Button>
        </>}
      </div>
    </form>
  );
}
