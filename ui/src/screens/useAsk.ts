import { useState } from "react";
import { applyEvent, askActivity, askScope, updateAsk } from "../ask";
import type { AskEntry, AskEvent, AskHistory } from "../ask";
import { askStream, cancelAsk, toFailure } from "../core";
import type { AskLimits } from "./settingsCatalog";

export function useAsk(root: string | undefined, worktree: string, server: string, harness: boolean, limits: AskLimits | { problem: string }) {
  const [history, setHistory] = useState(() => new Map<string, AskHistory>());
  const scope = askScope(root, worktree);
  const { entries, draft } = history.get(scope) ?? { entries: [], draft: "" };
  const { running, busyElsewhere } = askActivity(history, scope);
  const update = (change: (state: AskHistory) => AskHistory) => setHistory((all) => updateAsk(all, scope, change));
  const setDraft = (draft: string) => update((state) => ({ ...state, draft }));
  const change = (id: string, next: (entry: AskEntry) => AskEntry) =>
    update((state) => ({ ...state, entries: state.entries.map((entry) => (entry.id === id ? next(entry) : entry)) }));

  const ask = (question: string, place: string) => {
    if (!root || running || busyElsewhere !== undefined) return;
    const id = crypto.randomUUID();
    const entry: AskEntry = { id, question, worktree, place, startedAt: Date.now(), steps: [], state: "running" };
    update((state) => ({ entries: [...state.entries, entry], draft: "" }));
    const sent = "problem" in limits ? Promise.reject(new Error(limits.problem)) : askStream(root, id, question, worktree, server, harness, limits, (event: AskEvent) => change(id, (entry) => applyEvent(entry, event, Date.now())));
    sent.catch((reason: unknown) =>
      change(id, (entry) => (entry.state === "running" ? { ...entry, state: "failed", failure: toFailure(reason), endedAt: Date.now() } : entry)),
    );
  };
  const stop = () => {
    if (running) void cancelAsk(running.id);
  };
  const clear = () => update((state) => ({ ...state, entries: state.entries.filter(({ state }) => state === "running") }));
  return { scope, entries, running, busyElsewhere, draft, setDraft, ask, stop, clear };
}

export type AskState = ReturnType<typeof useAsk>;
