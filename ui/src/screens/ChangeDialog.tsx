import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { createPortal } from "react-dom";
import { failureReason, readFileDiff } from "../core";
import type { FileVersion } from "../core";
import { blocksOf } from "../diffAuthors";
import { count } from "../format";
import { BranchIcon, Button, ChevronDownIcon, CloseIcon, DiffView, EyeOffIcon, IconButton, InlineIcon, MinusIcon, OpenFileIcon, PlusIcon, SplitIcon, TrashIcon } from "../kit";
import type { DiffMode } from "../kit";
import { isImage, isSubmodule } from "../diffKinds";
import { isLoadable, unreadTip } from "../omitted";
import { canIgnore, isUntracked, linesPick, nearestKey, wholePick } from "../localChanges";
import { ImageDiff } from "./ImageDiff";
import { LocalChanges, Question } from "./LocalChanges";
import { LineCounts, PathName, StatusLetter } from "./ReviewFiles";
import { toReviewFile } from "./reviewFile";
import { foldsOf, useExpansions } from "./useExpansions";
import { useAnswer } from "./useReview";
import type { LocalChangesState } from "./useLocalChanges";
import "./sessionDiffDialog.css";

const LABELS = { comment: "", redacted: "đã che", redactedReason: "Có thể chứa secret" };
const NO_CARDS = new Map<number, ReactNode>();

export interface ChangeView {
  modelServer: string;
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  onOpenFile: (worktree: string, path: string, line?: number) => void;
}

interface Props extends Omit<ChangeView, "modelServer"> {
  state: LocalChangesState;
  opened: string | undefined;
  onOpen: (key: string) => void;
  onClose: () => void;
  notice?: ReactNode;
  left?: string[];
}

export function ChangeDialog({ state, opened, onOpen, onClose, notice, left, mode, onMode, onOpenFile }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const landing = useRef<"first" | "last">("first");
  const seat = useRef<{ side: "staged" | "unstaged"; at: number }>({ side: "unstaged", at: 0 });
  const [position, setPosition] = useState(0);
  const [selection, setSelection] = useState<{ anchor: number; head: number }>();
  const [isAsking, setAsking] = useState(false);
  const [isUntracking, setUntracking] = useState(false);
  const { entries, data, isBusy } = state;
  const at = entries.findIndex(({ key }) => key === opened);
  const entry = entries[at];
  const expansions = useExpansions(state.worktree);
  const isStaged = entry?.side === "staged";
  const before: FileVersion | null = isStaged ? (data?.head ? { kind: "commit", commit: data.head } : null) : { kind: "staged" };
  const after: FileVersion = { kind: isStaged ? "staged" : "worktree" };
  const hiddenPath = entry?.omitted && isLoadable(entry.omitted) ? entry.path : undefined;
  const ask = useCallback(() => readFileDiff(state.worktree, hiddenPath!, before, after), [state.worktree, hiddenPath, isStaged, data]);
  const loaded = useAnswer(hiddenPath === undefined ? undefined : ask);
  const [kept, setKept] = useState<{ key: string | undefined; data: typeof loaded.data }>();
  if (loaded.data && loaded.data !== kept?.data) setKept({ key: opened, data: loaded.data });
  const read = hiddenPath !== undefined && kept?.key === opened ? kept?.data : undefined;
  const source = entry?.file ?? read?.files[0];
  const omitted = hiddenPath === undefined ? entry?.omitted : read?.omitted[0];
  const file = useMemo(() => source && toReviewFile(source, expansions.of(source)), [source, expansions]);
  const rows = file?.rows ?? [];
  const blocks = useMemo(() => blocksOf(rows, () => true), [file]);
  const block = blocks[Math.min(position, blocks.length - 1)];
  const mark = block && `${rows[block.first]!.oldNumber}:${rows[block.first]!.newNumber}`;

  useEffect(() => {
    const element = dialog.current!;
    element.showModal();
    (element.querySelector<HTMLElement>(".rv-file[aria-current] > button") ?? element.querySelector("textarea"))?.focus();
    return () => element.close();
  }, []);
  useEffect(() => {
    if (!document.activeElement || document.activeElement === document.body) stage.current?.focus({ preventScroll: true });
  });
  useEffect(() => {
    if (entry) {
      seat.current = { side: entry.side, at: entries.filter(({ side }) => side === entry.side).indexOf(entry) };
    } else if (data) {
      const next = nearestKey(entries, seat.current.side, seat.current.at);
      if (next) onOpen(next);
    }
  }, [entries, entry]);
  useEffect(() => {
    setPosition(landing.current === "last" ? Math.max(0, blocks.length - 1) : 0);
    landing.current = "first";
  }, [opened]);
  useEffect(() => {
    setSelection(undefined);
    setAsking(false);
    setUntracking(false);
  }, [opened, file, position]);
  useEffect(() => {
    if (block) stage.current?.querySelector("[data-head]")?.scrollIntoView({ block: "center" });
    else stage.current?.scrollTo({ top: 0 });
  }, [opened, mark, mode]);

  const move = (delta: number) => {
    const next = entries[at + delta];
    if (next) onOpen(next.key);
    return !!next;
  };
  const step = (delta: number) => {
    const next = Math.min(position, blocks.length - 1) + delta;
    if (blocks[next]) return setPosition(next);
    landing.current = delta < 0 ? "last" : "first";
    if (!move(delta)) landing.current = "first";
  };
  const chosen = selection ? { first: Math.min(selection.anchor, selection.head), last: Math.max(selection.anchor, selection.head) } : block;
  const pick = entry?.file && chosen && linesPick(entry.path, rows, (index) => index >= chosen.first && index <= chosen.last);
  const size = pick?.lines ? pick.lines.added.length + pick.lines.removed.length : 0;
  const isWhole = blocks.length === 1 && !selection;
  const target = isWhole || (entry && !entry.file) ? entry && wholePick(entry) : pick;
  const what = isWhole || !entry?.file ? "tệp" : selection ? `${count(size)} dòng` : "khối";
  const isBlocked = isBusy || !target || (!!selection && size === 0);
  const apply = () => target && !isBlocked && void (isStaged ? state.unstage : state.stage)([target]);

  const onKeyDown = (event: KeyboardEvent) => {
    event.stopPropagation();
    if ((event.key.toLowerCase() === "g" && (event.metaKey || event.ctrlKey)) || event.key === "F4") {
      event.preventDefault();
      step(event.shiftKey ? -1 : 1);
    } else if (event.key === "Enter" && event.target === stage.current) {
      event.preventDefault();
      apply();
    } else if ((event.key === "ArrowDown" || event.key === "ArrowUp") && (event.target as Element).closest(".lc-file")) {
      event.preventDefault();
      if (move(event.key === "ArrowDown" ? 1 : -1)) requestAnimationFrame(() => dialog.current?.querySelector<HTMLElement>(".rv-file[aria-current] > button")?.focus());
    }
  };
  const canOpen = entry && !hiddenPath && source?.status !== "deleted" && !isSubmodule(source);
  const lineAt = block && rows.slice(block.first).find(({ newNumber }) => newNumber !== undefined)?.newNumber;
  return createPortal(
    <dialog ref={dialog} className="sd-dialog" aria-label="Thay đổi chưa commit" onCancel={(event) => { event.preventDefault(); onClose(); }} onKeyDown={onKeyDown}
      onClick={(event) => event.target === event.currentTarget && onClose()}>
      <div className="sd-frame">
        <header className="sd-head">
          <BranchIcon />
          <strong>{data?.branch ?? "HEAD tách rời"}</strong>
          <i />
          {blocks.length > 0 && <span role="status" className="sd-position" aria-label={`Thay đổi ${Math.min(position, blocks.length - 1) + 1} trong ${blocks.length}`}>{count(Math.min(position, blocks.length - 1) + 1)}/{count(blocks.length)}</span>}
          <IconButton label="Thay đổi trước" shortcut="⇧⌘G" className="rv-prev" onClick={() => step(-1)}><ChevronDownIcon /></IconButton>
          <IconButton label="Thay đổi sau" shortcut="⌘G" onClick={() => step(1)}><ChevronDownIcon /></IconButton>
          <IconButton label={mode === "inline" ? "Xem hai bên" : "Xem một cột"} onClick={() => onMode(mode === "inline" ? "split" : "inline")}>{mode === "inline" ? <SplitIcon /> : <InlineIcon />}</IconButton>
          <IconButton label="Đóng" shortcut="Esc" onClick={onClose}><CloseIcon /></IconButton>
        </header>
        <nav className="sd-list" aria-label="Thay đổi chưa commit"><LocalChanges state={state} mode={mode} onMode={onMode} opened={opened} onOpen={onOpen} onOpenFile={(path) => { onClose(); onOpenFile(state.worktree, path); }} notice={notice} left={left} /></nav>
        <section className="sd-file" aria-label={entry?.path ?? "Tệp"}>
          {entry && <header>
            {source ? <StatusLetter file={source} /> : entry.omitted?.status && <StatusLetter file={{ status: entry.omitted.status, old_path: null }} />}
            <span className="sd-path"><PathName path={entry.path} /></span>
            <i />
            {file && <LineCounts added={file.added} removed={file.removed} />}
            {isUntracking ? <Question label="git rm --cached" icon={<EyeOffIcon />} onYes={() => { setUntracking(false); void state.ignore([entry.path]); }} onNo={() => setUntracking(false)} /> : isAsking && target ? <Question onYes={() => { setAsking(false); void state.discardPicks([target]); }} onNo={() => setAsking(false)} /> : <>
              {!isStaged && !entry.file?.old_path && !isSubmodule(entry.file) && <IconButton isDanger label={`Bỏ ${what}`} disabled={isBlocked} onClick={() => setAsking(true)}><TrashIcon /></IconButton>}
              {canIgnore(entry) && <Button icon={<EyeOffIcon />} disabled={isBusy} onClick={() => (isUntracked(entry) ? void state.ignore([entry.path]) : setUntracking(true))}>Add to .gitignore</Button>}
              <Button icon={isStaged ? <MinusIcon /> : <PlusIcon />} disabled={isBlocked} onClick={apply}>{isStaged ? "Bỏ stage" : "Stage"} {what}</Button>
            </>}
            {canOpen && <IconButton label="Mở tệp" onClick={() => { onClose(); onOpenFile(state.worktree, entry.path, lineAt); }}><OpenFileIcon /></IconButton>}
          </header>}
          {omitted && !isImage(omitted) && <p className="sd-notice" role="status">{unreadTip(omitted)}</p>}
          {loaded.failure && <p className="sd-notice" role="alert">{failureReason(loaded.failure)}</p>}
          {read?.truncated && <p className="sd-notice" role="status">Đã cắt ở 1 MB</p>}
          {expansions.problem && <p className="sd-notice" role="alert">{expansions.problem}</p>}
          <div ref={stage} className="fl-code rv-stack sd-code" tabIndex={0} role="region" aria-label="Diff" aria-busy={isBusy || loaded.isBusy}>
            {entry && omitted && isImage(omitted) && <ImageDiff worktree={state.worktree} path={entry.path} before={before} after={after} isSplit={mode === "split"} version={data} />}
            {file && rows.length > 0 && <div className="sd-body"><DiffView rows={rows} headers={file.headers} mode={mode} labels={LABELS} cards={NO_CARDS} folds={foldsOf(file, { kind: isStaged ? "staged" : "worktree" }, expansions)}
              span={chosen && { ...chosen, head: selection?.head ?? chosen.first }}
              onPick={(index, keepAnchor) => entry?.file && setSelection((before) => ({ anchor: keepAnchor && before && rows[before.anchor]?.hunk === rows[index]?.hunk ? before.anchor : index, head: index }))} /></div>}
          </div>
        </section>
      </div>
    </dialog>,
    document.querySelector(".fl-root") ?? document.body,
  );
}
