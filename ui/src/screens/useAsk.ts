import { useState } from "react";
import { applyEvent } from "../ask";
import type { AskEntry, AskEvent } from "../ask";
import { askStream, cancelAsk, toFailure } from "../core";
import { useStable } from "./useStable";

export function useAsk(server: string, harness: boolean) {
  const [entries, setEntries] = useState<AskEntry[]>([]);
  const [draft, setDraft] = useState("");
  const running = entries.find(({ state }) => state === "running");
  const change = (id: string, next: (entry: AskEntry) => AskEntry) => setEntries((all) => all.map((entry) => (entry.id === id ? next(entry) : entry)));

  const ask = useStable((question: string, worktree: string, place: string) => {
    if (running) return;
    const id = crypto.randomUUID();
    setEntries((all) => [...all, { id, question, worktree, place, startedAt: Date.now(), steps: [], state: "running" }]);
    setDraft("");
    askStream(id, question, worktree, server, harness, (event: AskEvent) => change(id, (entry) => applyEvent(entry, event, Date.now()))).catch((reason: unknown) =>
      change(id, (entry) => (entry.state === "running" ? { ...entry, state: "failed", failure: toFailure(reason), endedAt: Date.now() } : entry)),
    );
  });
  const stop = useStable(() => {
    if (running) void cancelAsk(running.id);
  });
  const clear = useStable(() => setEntries((all) => all.filter(({ state }) => state === "running")));
  return { entries, running, draft, setDraft, ask, stop, clear };
}

export type AskState = ReturnType<typeof useAsk>;
