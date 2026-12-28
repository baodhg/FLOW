import { useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import type { PendingOperation } from "../core";
import { count } from "../format";
import { BranchIcon, Button, CheckIcon, ChevronDownIcon, CloseIcon, FileIcon, IconButton, MinusIcon, PlusIcon, TrashIcon, UndoIcon } from "../kit";
import { commitBlocker, isSecret, wholePick } from "../localChanges";
import type { ChangeEntry, ChangeSide } from "../localChanges";
import { LineCounts, OMITTED_LABELS, PathName, StatusLetter } from "./ReviewFiles";
import { toReviewFile } from "./reviewFile";
import type { LocalChangesState } from "./useLocalChanges";
import "./localChanges.css";

const PENDING: Record<PendingOperation, string> = { merge: "Đang merge", rebase: "Đang rebase", cherry_pick: "Đang cherry-pick", revert: "Đang revert" };
const TITLES: Record<ChangeSide, string> = { staged: "Đã stage", unstaged: "Chưa stage" };

interface Props {
  state: LocalChangesState;
  opened?: string;
  onOpen: (key: string) => void;
  notice?: ReactNode;
}

export function LocalChanges({ state, opened, onOpen, notice }: Props) {
  const { data, entries, problem } = state;
  const staged = entries.filter(({ side }) => side === "staged");
  const unstaged = entries.filter(({ side }) => side === "unstaged");
  return (
    <div className="lc-root">
      <CommitBox state={state} staged={staged.length} />
      {problem && <p className="lc-problem" role="alert">{problem}</p>}
      {notice}
      {state.discard && (
        <p className="lc-undo" role="status">
          <span data-tip={state.discard.paths.join("\n")}>Đã bỏ {state.discard.paths.length === 1 ? state.discard.paths[0]!.split("/").at(-1) : `${count(state.discard.paths.length)} tệp`}</span>
          <Button icon={<UndoIcon />} disabled={state.isBusy} onClick={() => void state.undo()}>Hoàn tác</Button>
        </p>
      )}
      {data && data.conflicts.length > 0 && (
        <section aria-label="Xung đột">
          <div className="lc-title"><b>Xung đột</b><em>{count(data.conflicts.length)}</em></div>
          <ul>{data.conflicts.map((path) => <li key={path} className="rv-omitted"><PathName path={path} /></li>)}</ul>
        </section>
      )}
      <Section side="staged" entries={staged} state={state} opened={opened} onOpen={onOpen} />
      <Section side="unstaged" entries={unstaged} state={state} opened={opened} onOpen={onOpen} />
      {data && entries.length === 0 && data.conflicts.length === 0 && <p className="lc-empty">Không có thay đổi chưa commit</p>}
    </div>
  );
}

function CommitBox({ state, staged }: { state: LocalChangesState; staged: number }) {
  const { data, message, isBusy } = state;
  const blocker = data ? commitBlocker(data, message) : "Đang đọc";
  const commit = () => !blocker && !isBusy && void state.commit();
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey)) return;
    event.preventDefault();
    commit();
  };
  return (
    <form className="lc-commit" onSubmit={(event) => { event.preventDefault(); commit(); }}>
      <textarea aria-label="Nội dung commit" placeholder="Nội dung commit" rows={2} value={message} onChange={(event) => state.onMessage(event.target.value)} onKeyDown={onKeyDown} />
      <div>
        <span className="lc-branch" data-tip={data?.upstream ? `Theo ${data.upstream}` : "Chưa có nhánh trên remote"}>
          <BranchIcon /><b>{data ? data.branch ?? "HEAD tách rời" : ""}</b>
          {!!data?.ahead && <small aria-label={`Trước ${data.ahead} commit`}>↑{count(data.ahead)}</small>}
          {!!data?.behind && <small aria-label={`Sau ${data.behind} commit`}>↓{count(data.behind)}</small>}
        </span>
        {data?.pending && <span className="rv-warn">{PENDING[data.pending]}</span>}
        <Button type="submit" variant="primary" icon={<CheckIcon />} disabled={!!blocker || isBusy} data-tip={blocker} data-tip-key="⌘↵">Commit{staged > 0 && ` ${count(staged)} tệp`}</Button>
      </div>
    </form>
  );
}

function Section({ side, entries, state, opened, onOpen }: { side: ChangeSide; entries: ChangeEntry[]; state: LocalChangesState; opened?: string; onOpen: (key: string) => void }) {
  const [isOpen, setOpen] = useState(true);
  const [asked, setAsked] = useState<string>();
  if (entries.length === 0) return null;
  const isStaged = side === "staged";
  const usual = isStaged ? entries : entries.filter((entry) => !isSecret(entry));
  const secret = entries.length - usual.length;
  const move = isStaged ? state.unstage : state.stage;
  const discard = (chosen: ChangeEntry[]) => {
    setAsked(undefined);
    void state.discardPicks(chosen.map(wholePick));
  };
  const ALL = "";
  return (
    <section aria-label={TITLES[side]}>
      <div className="lc-title">
        <button type="button" className="rv-group" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}><ChevronDownIcon /><b>{TITLES[side]}</b></button>
        {asked === ALL ? <Question onYes={() => discard(usual)} onNo={() => setAsked(undefined)} /> : <>
          {!isStaged && <IconButton label="Bỏ mọi thay đổi" disabled={state.isBusy || usual.length === 0} onClick={() => setAsked(ALL)}><TrashIcon /></IconButton>}
          <IconButton label={isStaged ? "Bỏ stage tất cả" : secret > 0 ? `Stage tất cả, trừ ${secret} tệp giống bí mật` : "Stage tất cả"} disabled={state.isBusy || usual.length === 0} onClick={() => void move(usual.map(wholePick))}>{isStaged ? <MinusIcon /> : <PlusIcon />}</IconButton>
          <em>{count(entries.length)}</em>
        </>}
      </div>
      {isOpen && (
        <ul>
          {entries.map((entry) => (
            <li key={entry.key} className="rv-file lc-file" aria-current={entry.key === opened || undefined} onClick={() => onOpen(entry.key)}>
              <button type="button" aria-haspopup="dialog" data-tip={entry.path}><FileIcon /><PathName path={entry.path} /></button>
              {asked === entry.path ? <Question onYes={() => discard([entry])} onNo={() => setAsked(undefined)} /> : <>
                <span className="lc-actions" onClick={(event) => event.stopPropagation()}>
                  {!isStaged && !entry.file?.old_path && <IconButton label={`Bỏ thay đổi ${entry.path}`} disabled={state.isBusy} onClick={() => setAsked(entry.path)}><TrashIcon /></IconButton>}
                  <IconButton label={`${isStaged ? "Bỏ stage" : "Stage"} ${entry.path}`} disabled={state.isBusy} onClick={() => void move([wholePick(entry)])}>{isStaged ? <MinusIcon /> : <PlusIcon />}</IconButton>
                </span>
                <EntryMark entry={entry} />
              </>}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function EntryMark({ entry }: { entry: ChangeEntry }) {
  if (!entry.file) return <small className={isSecret(entry) ? "rv-warn" : undefined}>{OMITTED_LABELS[entry.reason!] ?? entry.reason}</small>;
  const { added, removed } = toReviewFile(entry.file);
  return <><LineCounts added={added} removed={removed} /><StatusLetter file={entry.file} /></>;
}

export function Question({ onYes, onNo }: { onYes: () => void; onNo: () => void }) {
  return (
    <span className="lc-question" role="group" aria-label="Bỏ thay đổi?" onClick={(event) => event.stopPropagation()}>
      <Button variant="danger" icon={<TrashIcon />} autoFocus onClick={onYes}>Bỏ</Button>
      <IconButton label="Giữ lại" onClick={onNo}><CloseIcon /></IconButton>
    </span>
  );
}
