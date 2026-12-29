import { useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, ReactNode } from "react";
import type { AgentRequest } from "../agentWorkflow";
import { conflictRequest, headline, shortCommit, solutionOf, takenSource, takenText } from "../conflicts";
import { failureReason, readConflict, readConflicts } from "../core";
import type { Failure, ConflictEnd, ConflictFile, ConflictHunk, HunkSide, ShownConflict, ShownConflicts, SideAgents, Take } from "../core";
import { count } from "../format";
import { BranchIcon, Button, CheckIcon, ChevronDownIcon, CloseIcon, DiffView, FileIcon, IconButton, OpenFileIcon, SendIcon, UndoIcon } from "../kit";
import type { DiffMode } from "../kit";
import { unreadTip } from "../omitted";
import type { Peer } from "../sessionDiff";
import { Agents } from "./Agents";
import { ConflictMark, PendingBar, UndoRow, Waiting } from "./GitHead";
import { PathName } from "./ReviewFiles";
import { toReviewFile } from "./reviewFile";
import type { LocalChangesState } from "./useLocalChanges";
import { useAnswer } from "./useReview";
import { isGitKey, isStepKey } from "./useStepKeys";
import "./conflictView.css";
import { t } from "../language";

const LABELS = { comment: "", get redacted() { return t("redacted"); }, get redactedReason() { return t("mayContainSecrets"); } };
const NO_CARDS = new Map<number, ReactNode>();
const drafts = new Map<string, (Take | undefined)[]>();

interface Props {
  state: LocalChangesState;
  bar: ReactNode;
  opened: string | undefined;
  onOpen: (path: string) => void;
  agents: Peer[];
  path: string;
  mode: DiffMode;
  onCompose: (request: AgentRequest) => void;
  onOpenFile: (path: string) => void;
  onClose: () => void;
}

export function ConflictView({ state, bar, opened, onOpen, agents, path, mode, onCompose, onOpenFile, onClose }: Props) {
  const { worktree, data } = state;
  const frame = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState(0);
  const [, setTurn] = useState(0);
  const askList = useCallback(() => readConflicts(worktree), [worktree, data]);
  const askFile = useCallback(() => readConflict(worktree, opened!), [worktree, opened, data]);
  const list = useKept(useAnswer(askList), worktree);
  const files = list.data?.files ?? [];
  const open = files.filter(({ is_resolved }) => !is_resolved);
  const file = files.find((item) => item.path === opened);
  const detail = useKept(useAnswer(file && !file.is_resolved ? askFile : undefined), opened);
  const conflict = file && !file.is_resolved && detail.data?.path === opened ? detail.data : undefined;
  const key = conflict && `${worktree}\0${conflict.path}\0${conflict.revision}`;
  const takes = (key && drafts.get(key)) || [];
  const isAnswered = !!conflict && conflict.hunks.length > 0;
  const solution = conflict && !conflict.change && !conflict.skipped ? solutionOf(conflict.hunks.length, takes) : undefined;
  const missing = conflict ? conflict.hunks.filter((_, index) => !takes[index]).length : 0;
  const take = (index: number, next: Take | undefined) => {
    const all = [...takes];
    all[index] = next;
    drafts.set(key!, all);
    setTurn((turn) => turn + 1);
  };
  const first = open[0]?.path;
  useEffect(() => {
    if (list.data && first !== undefined && (!file || file.is_resolved)) onOpen(first);
  }, [list.data, first, file?.is_resolved]);
  useEffect(() => setPosition(0), [opened]);
  useEffect(() => {
    frame.current?.querySelector(`[data-hunk="${position}"]`)?.scrollIntoView({ block: "start" });
  }, [position]);

  const step = (delta: number) => {
    const next = position + delta;
    if (conflict?.hunks[next]) return setPosition(next);
    const other = open[open.findIndex((item) => item.path === opened) + delta];
    if (other) onOpen(other.path);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (isGitKey(event)) return;
    event.stopPropagation();
    if (isStepKey(event)) {
      event.preventDefault();
      step(event.shiftKey ? -1 : 1);
      return;
    }
    const delta = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (delta === undefined || !(event.target as Element).closest(".sd-list")) return;
    event.preventDefault();
    const next = files[files.findIndex((item) => item.path === opened) + delta];
    if (!next) return;
    onOpen(next.path);
    requestAnimationFrame(() => frame.current?.querySelector<HTMLElement>(".rv-file[aria-current] > button")?.focus());
  };
  const title = list.data && headline(list.data);
  const problem = state.problem ?? (list.failure && failureReason(list.failure));
  const refused = detail.failure && failureReason(detail.failure);
  const assign = (paths: string[]) => onCompose({ worktree: path, attachments: [], instruction: conflictRequest(list.data!, paths) });
  const row = (item: ConflictFile) => <ConflictFileRow key={item.path} file={item} sides={list.data!.agents[item.path]} agents={agents} isOpen={item.path === opened} onOpen={() => onOpen(item.path)} />;
  return (
    <div ref={frame} className="sd-frame cf-frame" onKeyDown={onKeyDown}>
      <header className="sd-head">
        {bar}
        {title && <span className="sd-branch cf-title"><b>{title.name}</b><BranchIcon /><b>{title.from}</b><span>→</span><b>{title.to}</b></span>}
        <i />
        {files.length > 0 && <span role="status" className="cf-progress">{t("resolvedOfTotal", { resolved: count(files.length - open.length), total: count(files.length) })}</span>}
        <IconButton label={t("previousConflict")} shortcut="⇧⌘G" className="rv-prev" disabled={!conflict} onClick={() => step(-1)}><ChevronDownIcon /></IconButton>
        <IconButton label={t("nextConflict")} shortcut="⌘G" disabled={!conflict} onClick={() => step(1)}><ChevronDownIcon /></IconButton>
        <IconButton label={t("close")} shortcut="Esc" onClick={onClose}><CloseIcon /></IconButton>
      </header>
      <nav className="sd-list" aria-label={t("conflictedFiles")}>
        <div className="lc-root">
          {data?.pending && <PendingBar pending={data.pending} state={state} />}
          <Waiting state={state} />
          {problem && <p className="lc-problem" role="alert">{problem}</p>}
          <UndoRow state={state} />
          {list.data && <>
            <FileGroup name="Conflict" files={open} row={row} />
            <FileGroup name={t("conflictResolved")} files={files.filter(({ is_resolved }) => is_resolved)} row={row} />
          </>}
        </div>
      </nav>
      <section className="sd-file" aria-label={opened ?? t("files")}>
        {file && list.data && <header>
          {!file.is_resolved && <ConflictMark state={file.state} />}
          <FileIcon path={file.path} status={file.is_resolved ? null : "conflict"} />
          <span className="sd-path"><PathName path={file.path} /></span>
          {isAnswered && <small className="cf-place">{t("conflictPositionOfTotal", { position: count(position + 1), total: count(conflict.hunks.length) })}</small>}
          <i />
          {!file.is_resolved && <Button icon={<SendIcon />} onClick={() => assign([file.path])}>{t("handToAgent")}</Button>}
          {conflict && !conflict.change && !conflict.skipped && <Button variant="primary" icon={<CheckIcon />} disabled={!solution || state.isWriting} data-tip={solution ? "git add" : t("countConflictsNotChosen", { count: count(missing) })} onClick={() => solution && void state.resolve(conflict.path, conflict.revision, solution)}>{t("markResolved")}</Button>}
          <IconButton label={t("openFile")} onClick={() => onOpenFile(file.path)}><OpenFileIcon /></IconButton>
        </header>}
        {refused && <p className="sd-notice" role="alert">{refused}</p>}
        <div className="cf-stage" tabIndex={0} role="region" aria-label="Conflict">
          {list.data && files.length === 0 && <p className="sd-empty">{t("noConflictsLeft")}</p>}
          {file?.is_resolved && <p className="sd-empty">{t("conflictResolved")}</p>}
          {conflict && list.data && (file && (conflict.change || conflict.skipped) ?
            <WholeFile conflict={conflict} file={file} list={list.data} agents={agents} mode={mode} isBusy={state.isWriting} onTake={(side) => void state.resolve(conflict.path, conflict.revision, { kind: "side", side })} /> :
            conflict.hunks.length === 0 ? <p className="sd-empty">{t("noConflictMarkersLeft")}</p> :
              conflict.hunks.map((hunk, index) => <Hunk key={`${key}${index}`} index={index} total={conflict.hunks.length} hunk={hunk} list={list.data!} owners={conflict.agents[index]} agents={agents} take={takes[index]} onTake={(next) => take(index, next)} />))}
        </div>
      </section>
    </div>
  );
}

function useKept<T>(answer: { data?: T; failure?: Failure }, place: string | undefined) {
  const [kept, setKept] = useState<{ place?: string; data?: T }>({});
  if (answer.data !== undefined && answer.data !== kept.data) setKept({ place, data: answer.data });
  return { data: answer.data ?? (kept.place === place && !answer.failure ? kept.data : undefined), failure: answer.failure };
}

function FileGroup({ name, files, row }: { name: string; files: ConflictFile[]; row: (file: ConflictFile) => ReactNode }) {
  if (files.length === 0) return null;
  return (
    <section aria-label={name}>
      <div className="lc-title"><b>{name}</b><em>{count(files.length)}</em></div>
      <ul>{files.map(row)}</ul>
    </section>
  );
}

export function ConflictFileRow({ file, sides, agents, isOpen, onOpen }: { file: ConflictFile; sides: SideAgents | undefined; agents: Peer[]; isOpen: boolean; onOpen: () => void }) {
  return (
    <li className="rv-file lc-file" aria-current={isOpen || undefined} onClick={onOpen}>
      <button type="button" data-tip={file.path}><FileIcon path={file.path} status={file.is_resolved ? null : "conflict"} /><PathName path={file.path} /></button>
      {sides && !file.is_resolved && <span className="cf-sides"><Agents ids={sides.current} agents={agents} isShort />{sides.current.length > 0 && sides.incoming.length > 0 && <i>×</i>}<Agents ids={sides.incoming} agents={agents} isShort /></span>}
      {file.is_resolved ? <span className="cf-done" role="img" aria-label={t("conflictResolved")}><CheckIcon /></span> : <ConflictMark state={file.state} />}
    </li>
  );
}

function SideHead({ side, end, ids, agents }: { side: "current" | "incoming"; end: ConflictEnd; ids: number[]; agents: Peer[] }) {
  const commit = shortCommit(end.commit);
  return (
    <header>
      <b>{side === "current" ? "Current" : "Incoming"}</b>
      <span className="cf-end" data-tip={[end.branch, end.commit].filter(Boolean).join("\n") || undefined}>{[end.branch, commit].filter(Boolean).join(" · ") || "stash"}</span>
      <i />
      <Agents ids={ids} agents={agents} />
    </header>
  );
}

function Lines({ before, side, after }: { before: string[]; side: HunkSide; after: string[] }) {
  const first = side.first_line;
  const number = (offset: number) => (first === null ? "" : first + offset);
  const line = (text: string, offset: number, isChanged: boolean) => <div key={offset} className="cf-line" data-changed={isChanged || undefined}><i>{number(offset)}</i><span>{text || " "}</span></div>;
  return (
    <div className="cf-code">
      {before.map((text, index) => line(text, index - before.length, false))}
      {side.lines.map((text, index) => line(text, index, true))}
      {side.lines.length === 0 && <div className="cf-line" data-changed=""><i /><span className="cf-none">{t("emptySide")}</span></div>}
      {after.map((text, index) => line(text, side.lines.length + index, false))}
    </div>
  );
}

function Hunk({ index, total, hunk, list, owners, agents, take, onTake }: { index: number; total: number; hunk: ConflictHunk; list: ShownConflicts; owners: SideAgents | undefined; agents: Peer[]; take: Take | undefined; onTake: (take: Take | undefined) => void }) {
  const text = takenText(hunk, take);
  const accept = (kind: "current" | "incoming" | "both", label: string) => <Button icon={take?.kind === kind ? <CheckIcon /> : <i className="cf-dot" />} className="cf-accept" data-kind={kind} aria-pressed={take?.kind === kind} onClick={() => onTake({ kind })}>{label}</Button>;
  const around = (lines: string[]) => lines.map((line, at) => <div key={at} className="cf-line"><i /><span>{line || " "}</span></div>);
  return (
    <article className="cf-hunk" data-hunk={index} data-take={take?.kind} aria-label={t("conflictIndexOfTotal", { index: index + 1, total })}>
      <div className="cf-pair">
        <section data-side="current">
          <SideHead side="current" end={list.current} ids={owners?.current ?? []} agents={agents} />
          <Lines before={hunk.before} side={hunk.current} after={hunk.after} />
          <footer>{accept("current", "Accept Current")}</footer>
        </section>
        <section data-side="incoming">
          <SideHead side="incoming" end={list.incoming} ids={owners?.incoming ?? []} agents={agents} />
          <Lines before={hunk.before} side={hunk.incoming} after={hunk.after} />
          <footer>{accept("incoming", "Accept Incoming")}{accept("both", "Accept Both")}</footer>
        </section>
      </div>
      <section className="cf-result" data-source={takenSource(hunk, take)} style={{ "--current-lines": hunk.current.lines.length } as CSSProperties}>
        <header><b>Result</b><i />{take && <Button icon={<UndoIcon />} onClick={() => onTake(undefined)}>{t("clearChoice")}</Button>}</header>
        <div className="cf-code">
          {around(hunk.before)}
          {hunk.redacted_lines > 0 ? <pre className="cf-answer">{take ? text : t("notChosenYet")}</pre> :
            <textarea className="cf-answer" aria-label={t("resultOfConflict", { index: index + 1 })} spellCheck={false} placeholder={t("notChosenYet")} rows={Math.max(1, text.split("\n").length)} value={text} onChange={(event) => onTake({ kind: "text", text: event.target.value })} />}
          {around(hunk.after)}
        </div>
      </section>
    </article>
  );
}

function WholeFile({ conflict, file, list, agents, mode, isBusy, onTake }: { conflict: ShownConflict; file: ConflictFile; list: ShownConflicts; agents: Peer[]; mode: DiffMode; isBusy: boolean; onTake: (side: "current" | "incoming") => void }) {
  const owners = list.agents[file.path];
  const shown = conflict.change?.files[0];
  const review = shown && toReviewFile(shown);
  const has = { current: file.state[0] !== "D" && file.state !== "UA", incoming: file.state[1] !== "D" && file.state !== "AU" };
  const side = (name: "current" | "incoming") => (
    <section data-side={name}>
      <SideHead side={name} end={list[name]} ids={owners?.[name] ?? []} agents={agents} />
      {!has[name] ? <p className="cf-gone">{t("fileDeleted")}</p> :
        review ? <div className="fl-code cf-diff"><DiffView rows={review.rows} headers={review.headers} mode={mode === "split" ? "inline" : mode} labels={LABELS} span={undefined} cards={NO_CARDS} onPick={() => {}} /></div> :
          <p className="cf-gone">{conflict.skipped ? unreadTip({ path: conflict.path, reason: conflict.skipped }) : t("fileKept")}</p>}
      <footer><Button icon={<i className="cf-dot" />} className="cf-accept" data-kind={name} disabled={isBusy} onClick={() => onTake(name)}>{name === "current" ? "Accept Current" : "Accept Incoming"}{has[name] ? "" : " (git rm)"}</Button></footer>
    </section>
  );
  return <article className="cf-hunk"><div className="cf-pair">{side("current")}{side("incoming")}</div></article>;
}
