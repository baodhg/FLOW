import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { commitChanges, discardChanges, draftCommitMessage, failureReason, ignoreFiles, readBranches, readChanges, resolveConflict, runGitAction, stageChanges, stopCommitDraft, undoDiscard, unstageChanges } from "../core";
import type { Branches, ChangePick, GitAction, LocalChanges, Solution } from "../core";
import { afterUndo, doingLabel, moreText, restoreOf, sendTo } from "../gitBranches";
import { entriesOf } from "../localChanges";
import type { Undoable } from "../gitBranches";
import type { ChangeEntry, CommitPlan } from "../localChanges";
import { landing } from "../partlyDone";
import { rereadUnsettled, watchChanges } from "../changeWatch";
import { shareInTick } from "../sessionDiff";
import { useAnswer } from "./useReview";
import { t } from "../language";

type Needs = "files" | "remote" | "both";

const undoTurn = (last: Undoable | undefined): Needs => (last && "id" in last ? "files" : "both");

interface Remembered {
  message: string;
  unread: string[];
  undoables: Undoable[];
}

const remembered = new Map<string, Remembered>();
const watchers = new Map<string, Set<() => void>>();
const sharedChanges = shareInTick(readChanges);
const sharedBranches = shareInTick(readBranches);
const NOTHING: Remembered = { message: "", unread: [], undoables: [] };

export interface LocalChangesState {
  worktree: string;
  data?: LocalChanges;
  entries: ChangeEntry[];
  problem?: string;
  isBusy: boolean;
  isWriting: boolean;
  message: string;
  onMessage: (message: string) => void;
  isDrafting: boolean;
  unread: string[];
  draft?: () => void;
  stopDraft: () => void;
  undoable?: Undoable;
  reload: () => void;
  stage: (picks: ChangePick[]) => Promise<boolean>;
  unstage: (picks: ChangePick[]) => Promise<boolean>;
  discardPicks: (picks: ChangePick[]) => Promise<boolean>;
  ignore: (paths: string[]) => Promise<boolean>;
  resolve: (path: string, revision: string, solution: Solution) => Promise<boolean>;
  undo: () => Promise<boolean>;
  commit: (picks?: ChangePick[], plan?: CommitPlan) => Promise<boolean>;
  branches?: Branches;
  doing?: string;
  waiting?: { action: GitAction; agents: { id: number; name: string }[]; lost: number };
  act: (action: GitAction | undefined, isConfirmed?: boolean) => Promise<boolean>;
  dismiss: () => void;
}

export function useLocalChanges(worktree: string, place: string, version: unknown, onWritten?: () => void, modelServer?: string): LocalChangesState {
  const ask = useCallback(() => sharedChanges(worktree), [worktree, version]);
  const { data, failure, isBusy: isReading, reload } = useAnswer(ask);
  useEffect(() => rereadUnsettled({ data, isBusy: isReading }, () => !document.hidden, reload), [data, isReading, reload]);
  const askBranches = useCallback(() => sharedBranches(worktree), [worktree, version]);
  const branches = useAnswer(askBranches);
  const [shownBranches, setShownBranches] = useState<{ worktree: string; data: Branches }>();
  const [doing, setDoing] = useState<string>();
  const [waiting, setWaiting] = useState<LocalChangesState["waiting"]>();
  if (branches.data && shownBranches?.data !== branches.data) setShownBranches({ worktree, data: branches.data });
  const [shown, setShown] = useState<{ worktree: string; data: LocalChanges }>();
  const [refused, setRefused] = useState<string>();
  const [isWriting, setWriting] = useState(false);
  const [isSending, setSending] = useState(false);
  const [, setTurn] = useState(0);
  const refresh = useRef(() => {});
  refresh.current = () => {
    setTurn((turn) => turn + 1);
    reload();
    branches.reload();
  };
  useEffect(() => {
    const watcher = () => refresh.current();
    const all = watchers.get(place) ?? new Set();
    watchers.set(place, all.add(watcher));
    return () => void all.delete(watcher);
  }, [place]);
  const outside = useRef(onWritten);
  outside.current = onWritten;
  useEffect(() => watchChanges(worktree, () => {
    refresh.current();
    outside.current?.();
  }), [worktree]);
  if (data && shown?.data !== data) setShown({ worktree, data });
  const latest = data ?? (shown?.worktree === worktree && !failure ? shown.data : undefined);
  const entries = useMemo(() => (latest ? [...entriesOf("staged", latest.staged), ...entriesOf("unstaged", latest.unstaged, latest.stamps)] : []), [latest]);
  const memory = remembered.get(place) ?? NOTHING;
  const remember = (change: Partial<Remembered>) => {
    remembered.set(place, { ...(remembered.get(place) ?? NOTHING), ...change });
    setTurn((turn) => turn + 1);
  };
  const drafting = useRef<object>(undefined);
  const [isDrafting, setDrafting] = useState(false);
  const stopDraft = useCallback(() => {
    if (!drafting.current) return;
    drafting.current = undefined;
    setDrafting(false);
    void stopCommitDraft();
  }, []);
  useEffect(() => stopDraft, [place, stopDraft]);
  const draft = async (server: string, revision: string) => {
    const turn = {};
    drafting.current = turn;
    setDrafting(true);
    setRefused(undefined);
    try {
      const { message, unread } = await draftCommitMessage(worktree, server, revision);
      if (drafting.current === turn && !remembered.get(place)?.message.trim()) remember({ message, unread });
    } catch (error) {
      if (drafting.current === turn) setRefused(failureReason(error));
    }
    if (drafting.current !== turn) return;
    drafting.current = undefined;
    setDrafting(false);
  };
  const known = branches.data ?? (shownBranches?.worktree === worktree ? shownBranches.data : undefined);
  const write = async (action: () => Promise<unknown>, needs: Needs = "files") => {
    if ((needs !== "remote" && isWriting) || (needs !== "files" && isSending)) return false;
    if (needs !== "remote") setWriting(true);
    if (needs !== "files") setSending(true);
    setRefused(undefined);
    try {
      await action();
      return true;
    } catch (error) {
      setRefused(failureReason(error));
      return false;
    } finally {
      if (needs !== "remote") setWriting(false);
      if (needs !== "files") {
        setSending(false);
        setDoing(undefined);
      }
      watchers.get(place)?.forEach((watcher) => watcher());
      onWritten?.();
    }
  };
  const act = (action: GitAction | undefined, isConfirmed = false) => write(async () => {
    if (!latest || !action) throw new Error(t("branchesNotReadYet"));
    setWaiting(undefined);
    setDoing(doingLabel(action));
    const answer = await runGitAction(worktree, action, latest.branch, isConfirmed);
    if (answer.state === "agents_running") setWaiting({ action, agents: answer.agents, lost: 0 });
    if (answer.state === "loses_commits" && action.kind === "delete_branch") setWaiting({ action: { ...action, loses_commits: true }, agents: [], lost: answer.commits });
    if (answer.state === "new_commits") setRefused(moreText(action, answer.commits));
    const restore = answer.state === "done" && known && restoreOf(action, known);
    if (["continue", "skip", "abort"].includes(action.kind)) remember({ undoables: memory.undoables.filter((item) => !("isResolve" in item)) });
    if (restore) remember({ undoables: [...memory.undoables, restore] });
  }, action?.kind === "push" || action?.kind === "fetch" ? "remote" : "both");
  const commit = async (picks: ChangePick[] = [], { amend = false, next }: CommitPlan = {}) => {
    let made: string | undefined;
    const isDone = await write(async () => {
      if (!latest?.staged_revision) throw new Error(t("filesStillInConflict"));
      const { branch, staged_revision: revision } = latest;
      made = await landing(() => commitChanges(worktree, memory.message, branch, revision, picks, amend), () => remember({ message: "", unread: [] }));
    }, amend ? "both" : "files");
    if (!isDone || !next) return isDone;
    const own = made && latest?.branch ? { branch: latest.branch, commit: made } : undefined;
    return act(sendTo(next === "sync" ? "sync" : "push", known, own));
  };
  return {
    worktree,
    data: latest,
    entries,
    problem: refused ?? (failure && failureReason(failure)) ?? (branches.failure && failureReason(branches.failure)),
    isBusy: isWriting || isSending,
    isWriting,
    message: memory.message,
    onMessage: (message) => remember({ message, unread: message ? memory.unread : [] }),
    isDrafting,
    unread: memory.unread,
    draft: modelServer && latest?.staged_revision && entries.some(({ side }) => side === "staged") ? () => void draft(modelServer, latest.staged_revision!) : undefined,
    stopDraft,
    undoable: memory.undoables.at(-1),
    reload: () => {
      reload();
      branches.reload();
    },
    branches: known,
    doing,
    waiting,
    dismiss: () => setWaiting(undefined),
    act,
    stage: (picks) => write(() => stageChanges(worktree, picks)),
    unstage: (picks) => write(() => {
      if (!latest?.staged_revision) throw new Error(t("filesStillInConflict"));
      if (!latest.is_settled) throw new Error("Changes are still moving. Refresh before unstaging.");
      return unstageChanges(worktree, picks, latest.staged_revision);
    }),
    discardPicks: (picks) => write(async () => {
      const id = await discardChanges(worktree, picks);
      remember({ undoables: [...memory.undoables, { id, paths: picks.map(({ path }) => path) }] });
    }),
    resolve: (path, revision, solution) => write(async () => {
      const id = await resolveConflict(worktree, path, revision, solution);
      remember({ undoables: [...memory.undoables, { id, paths: [path], isResolve: true }] });
    }),
    ignore: (paths) => write(() => ignoreFiles(worktree, paths)),
    undo: () => write(async () => {
      const last = memory.undoables.at(-1);
      if (!last || !latest) return;
      if ("id" in last) {
        const { undoables, notice } = afterUndo(memory.undoables, await undoDiscard(worktree, last.id));
        remember({ undoables });
        return setRefused(notice);
      }
      await landing<unknown>(() => runGitAction(worktree, last.action, latest.branch, false), () => remember({ undoables: memory.undoables.slice(0, -1) }));
    }, undoTurn(memory.undoables.at(-1))),
    commit,
  };
}
