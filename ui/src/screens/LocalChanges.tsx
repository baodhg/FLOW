import { useState } from "react";
import type { ReactNode } from "react";
import type { Branches, GitAction } from "../core";
import { stashName } from "../gitBranches";
import { isSubmodule } from "../diffKinds";
import { count, exactTime } from "../format";
import { ChevronDownIcon, EyeOffIcon, FileIcon, IconButton, LayersIcon, MinusIcon, OpenFileIcon, PlusIcon, TrashIcon, UndoIcon } from "../kit";
import { canIgnore, menuInputOf, isSecret, isUntracked, wholePick } from "../localChanges";
import type { ChangeEntry, ChangeSide } from "../localChanges";
import { Question } from "./Question";
import { LineCounts, PathName, OmittedMark, StatusLetter } from "./ReviewFiles";
import { toReviewFile } from "./reviewFile";
import type { LocalChangesState } from "./useLocalChanges";
import { useFileMenu } from "./useFileMenu";
import type { FilePlaces } from "./useFileMenu";
import "./localChanges.css";
import { labels, t } from "../language";

const TITLES: Record<ChangeSide, string> = labels({ staged: "staged", unstaged: "unstaged" });

interface Props {
  state: LocalChangesState;
  opened?: string;
  onOpen: (key: string) => void;
  places: FilePlaces;
  onLeave?: () => void;
  children: ReactNode;
}

export function LocalChanges({ state, opened, onOpen, places, onLeave = () => {}, children }: Props) {
  const { data, entries, branches } = state;
  const act = (action: GitAction) => void state.act(action);
  const openFile = (path: string) => {
    onLeave();
    places.onOpenFile(state.worktree, path);
  };
  const menu = useFileMenu(state.worktree, places, onLeave);
  const staged = entries.filter(({ side }) => side === "staged");
  const unstaged = entries.filter(({ side }) => side === "unstaged");
  return (
    <div className="lc-root">
      {children}
      {menu.view}
      <Section side="staged" entries={staged} menu={menu.show} onOpenFile={openFile} state={state} opened={opened} onOpen={onOpen} />
      <Section side="unstaged" entries={unstaged} menu={menu.show} onOpenFile={openFile} state={state} opened={opened} onOpen={onOpen} />
      {!!branches?.stashes.length && (
        <section aria-label="Stash">
          <div className="lc-title"><b>Stash</b><em>{count(branches.stashes.length)}</em></div>
          <ul>{branches.stashes.map((stash, index) => <StashRow key={stash.commit} name={`stash@{${index}}`} stash={stash} isBusy={state.isBusy} onAct={act} />)}</ul>
        </section>
      )}
      {data && !data.is_settled && <p className="lc-empty">{t("filesStillChanging")}</p>}
      {data?.is_settled && entries.length === 0 && data.conflicts.length === 0 && <p className="lc-empty">{t("noUncommittedChanges")}</p>}
    </div>
  );
}

function StashRow({ name, stash: { commit, message, created_at }, isBusy, onAct }: { name: string; stash: Branches["stashes"][number]; isBusy: boolean; onAct: (action: GitAction) => void }) {
  const [isAsking, setAsking] = useState(false);
  return (
    <li className="rv-file lc-stash" data-tip={`${name}: ${message}\n${exactTime(created_at * 1000)}`}>
      <LayersIcon /><code>{name}</code><b>{stashName(message)}</b>
      {isAsking ? <Question label="Drop" onYes={() => onAct({ kind: "drop_stash", commit })} onNo={() => setAsking(false)} /> : <>
        <IconButton isDanger label={`Drop ${name}`} disabled={isBusy} onClick={() => setAsking(true)}><TrashIcon /></IconButton>
        <IconButton label={`Pop ${name}`} disabled={isBusy} onClick={() => onAct({ kind: "unstash", commit })}><UndoIcon /></IconButton>
      </>}
    </li>
  );
}

function Section({ side, entries, state, opened, onOpen, onOpenFile, menu }: { onOpenFile: (path: string) => void; menu: ReturnType<typeof useFileMenu>["show"]; side: ChangeSide; entries: ChangeEntry[]; state: LocalChangesState; opened?: string; onOpen: (key: string) => void }) {
  const [isOpen, setOpen] = useState(true);
  const [asked, setAsked] = useState<string>();
  const [untracking, setUntracking] = useState<string>();
  if (entries.length === 0) return null;
  const isStaged = side === "staged";
  const usual = isStaged ? entries : entries.filter((entry) => !isSecret(entry));
  const secret = entries.length - usual.length;
  const move = isStaged ? state.unstage : state.stage;
  const droppable = usual.filter(({ file }) => !isSubmodule(file));
  const discard = (chosen: ChangeEntry[]) => {
    setAsked(undefined);
    void state.discardPicks(chosen.map(wholePick));
  };
  const ALL = "";
  return (
    <section aria-label={TITLES[side]}>
      <div className="lc-title">
        <button type="button" className="rv-group" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}><ChevronDownIcon /><b>{TITLES[side]}</b></button>
        {asked === ALL ? <Question onYes={() => discard(droppable)} onNo={() => setAsked(undefined)} /> : <>
          {!isStaged && <IconButton isDanger label={droppable.length < usual.length ? t("discardAllChangesExceptCountSubmodules", { count: usual.length - droppable.length }) : t("discardAllChanges")} disabled={state.isWriting || droppable.length === 0} onClick={() => setAsked(ALL)}><TrashIcon /></IconButton>}
          <IconButton label={isStaged ? t("unstageAll") : secret > 0 ? t("stageAllExceptCountFilesThat", { count: secret }) : t("stageAll")} disabled={state.isWriting || usual.length === 0} onClick={() => void move(usual.map(wholePick))}>{isStaged ? <MinusIcon /> : <PlusIcon />}</IconButton>
          <em>{count(entries.length)}</em>
        </>}
      </div>
      {isOpen && (
        <ul>
          {entries.map((entry) => {
            const input = menuInputOf([entry], { path: entry.path });
            const ignore = () => (isUntracked(entry) ? void state.ignore([entry.path]) : setUntracking(entry.path));
            const toggle = () => void move([wholePick(entry)]);
            return <li key={entry.key} className="rv-file lc-file" aria-current={entry.key === opened || undefined} onClick={() => onOpen(entry.key)}
              onContextMenu={(event) => menu(event, entry.path, input, { "open-changes": () => onOpen(entry.key), discard: () => setAsked(entry.path), stage: toggle, unstage: toggle, ignore })}>
              <button type="button" aria-haspopup="dialog" data-tip={entry.path}><FileIcon /><PathName path={entry.path} /></button>
              {untracking === entry.path ? <Question label="git rm --cached" icon={<EyeOffIcon />} onYes={() => { setUntracking(undefined); void state.ignore([entry.path]); }} onNo={() => setUntracking(undefined)} /> : asked === entry.path ? <Question onYes={() => discard([entry])} onNo={() => setAsked(undefined)} /> : <>
                <span className="lc-actions" onClick={(event) => event.stopPropagation()}>
                  {canIgnore(entry) && <IconButton label={`Add ${entry.path} to .gitignore`} disabled={state.isWriting} onClick={ignore}><EyeOffIcon /></IconButton>}
                  {!input.isDeleted && !input.isHidden && !isSubmodule(entry.file) && <IconButton label={`Open File ${entry.path}`} onClick={() => onOpenFile(entry.path)}><OpenFileIcon /></IconButton>}
                  {input.canDiscard && <IconButton isDanger label={`Discard Changes ${entry.path}`} disabled={state.isWriting} onClick={() => setAsked(entry.path)}><TrashIcon /></IconButton>}
                  <IconButton label={`${isStaged ? "Unstage" : "Stage"} Changes ${entry.path}`} disabled={state.isWriting} onClick={toggle}>{isStaged ? <MinusIcon /> : <PlusIcon />}</IconButton>
                </span>
                <EntryMark entry={entry} />
              </>}
            </li>;
          })}
        </ul>
      )}
    </section>
  );
}

function EntryMark({ entry }: { entry: ChangeEntry }) {
  if (!entry.file) return entry.omitted && <OmittedMark item={entry.omitted} />;
  const { added, removed } = toReviewFile(entry.file);
  return <><LineCounts added={added} removed={removed} /><StatusLetter file={entry.file} /></>;
}
