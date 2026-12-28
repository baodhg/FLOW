import { useCallback, useMemo, useState } from "react";
import { commitChanges, discardChanges, failureReason, readBranches, readChanges, runGitAction, stageChanges, undoDiscard, unstageChanges } from "../core";
import type { Branches, ChangePick, GitAction, LocalChanges } from "../core";
import { doingLabel, restoreOf } from "../gitBranches";
import { entriesOf } from "../localChanges";
import type { Restore } from "../gitBranches";
import type { ChangeEntry } from "../localChanges";
import { useAnswer } from "./useReview";

export type Undoable = { id: number; paths: string[] } | Restore;

interface Remembered {
  message: string;
  undoables: Undoable[];
}

const remembered = new Map<string, Remembered>();
const NOTHING: Remembered = { message: "", undoables: [] };

export interface LocalChangesState {
  worktree: string;
  data?: LocalChanges;
  entries: ChangeEntry[];
  problem?: string;
  isBusy: boolean;
  message: string;
  onMessage: (message: string) => void;
  undoable?: Undoable;
  reload: () => void;
  stage: (picks: ChangePick[]) => Promise<boolean>;
  unstage: (picks: ChangePick[]) => Promise<boolean>;
  discardPicks: (picks: ChangePick[]) => Promise<boolean>;
  undo: () => Promise<boolean>;
  commit: () => Promise<boolean>;
  branches?: Branches;
  doing?: string;
  waiting?: { action: GitAction; agents: { id: number; name: string }[]; lost: number };
  act: (action: GitAction, isConfirmed?: boolean) => Promise<boolean>;
  dismiss: () => void;
}

export function useLocalChanges(worktree: string, place: string, version: unknown, onWritten?: () => void): LocalChangesState {
  const ask = useCallback(() => readChanges(worktree), [worktree, version]);
  const { data, failure, reload } = useAnswer(ask);
  const askBranches = useCallback(() => readBranches(worktree), [worktree, version]);
  const branches = useAnswer(askBranches);
  const [shownBranches, setShownBranches] = useState<{ worktree: string; data: Branches }>();
  const [doing, setDoing] = useState<string>();
  const [waiting, setWaiting] = useState<LocalChangesState["waiting"]>();
  if (branches.data && shownBranches?.data !== branches.data) setShownBranches({ worktree, data: branches.data });
  const [shown, setShown] = useState<{ worktree: string; data: LocalChanges }>();
  const [refused, setRefused] = useState<string>();
  const [isWriting, setWriting] = useState(false);
  const [, setTurn] = useState(0);
  if (data && shown?.data !== data) setShown({ worktree, data });
  const latest = data ?? (shown?.worktree === worktree && !failure ? shown.data : undefined);
  const entries = useMemo(() => (latest ? [...entriesOf("staged", latest.staged), ...entriesOf("unstaged", latest.unstaged)] : []), [latest]);
  const memory = remembered.get(place) ?? NOTHING;
  const remember = (change: Partial<Remembered>) => {
    remembered.set(place, { ...(remembered.get(place) ?? NOTHING), ...change });
    setTurn((turn) => turn + 1);
  };
  const known = branches.data ?? (shownBranches?.worktree === worktree ? shownBranches.data : undefined);
  const write = async (action: () => Promise<unknown>) => {
    if (isWriting) return false;
    setWriting(true);
    setRefused(undefined);
    try {
      await action();
      return true;
    } catch (error) {
      setRefused(failureReason(error));
      return false;
    } finally {
      setWriting(false);
      setDoing(undefined);
      reload();
      branches.reload();
      onWritten?.();
    }
  };
  return {
    worktree,
    data: latest,
    entries,
    problem: refused ?? (failure && failureReason(failure)) ?? (branches.failure && failureReason(branches.failure)),
    isBusy: isWriting,
    message: memory.message,
    onMessage: (message) => remember({ message }),
    undoable: memory.undoables.at(-1),
    reload: () => {
      reload();
      branches.reload();
    },
    branches: known,
    doing,
    waiting,
    dismiss: () => setWaiting(undefined),
    act: (action, isConfirmed = false) => write(async () => {
      if (!latest) return;
      setWaiting(undefined);
      setDoing(doingLabel(action));
      const answer = await runGitAction(worktree, action, latest.branch, isConfirmed);
      if (answer.state === "agents_running") setWaiting({ action, agents: answer.agents, lost: 0 });
      if (answer.state === "loses_commits" && action.kind === "delete_branch") setWaiting({ action: { ...action, loses_commits: true }, agents: [], lost: answer.commits });
      const restore = answer.state === "done" && known && restoreOf(action, known);
      if (restore) remember({ undoables: [...memory.undoables, restore] });
    }),
    stage: (picks) => write(() => stageChanges(worktree, picks)),
    unstage: (picks) => write(() => unstageChanges(worktree, picks)),
    discardPicks: (picks) => write(async () => {
      const id = await discardChanges(worktree, picks);
      remember({ undoables: [...memory.undoables, { id, paths: picks.map(({ path }) => path) }] });
    }),
    undo: () => write(async () => {
      const last = memory.undoables.at(-1);
      if (!last || !latest) return;
      await ("id" in last ? undoDiscard(worktree, last.id) : runGitAction(worktree, last.action, latest.branch, false));
      remember({ undoables: memory.undoables.slice(0, -1) });
    }),
    commit: () => write(async () => {
      if (!latest?.staged_revision) return;
      await commitChanges(worktree, memory.message, latest.branch, latest.staged_revision);
      remember({ message: "" });
    }),
  };
}
