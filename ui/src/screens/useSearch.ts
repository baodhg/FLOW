import { useCallback, useEffect, useRef, useState } from "react";
import { cancelSearch, searchStream, toFailure } from "../core";
import type { ExactHit, Failure, Meta, SearchOptions, Success } from "../core";
import { mergeSearchHits } from "../searchHits";

const PAGE_SIZE = 50;
const TYPING_PAUSE_MS = 200;

interface SearchState {
  hits: ExactHit[];
  answered: string;
  isBusy: boolean;
  meta?: Meta;
  warnings: Success<ExactHit[]>["warnings"];
  failure?: Failure;
}

const NOTHING: SearchState = { hits: [], answered: "", isBusy: false, warnings: [] };

export function useSearch(query: string, onRead: (meta: Meta) => void, options: SearchOptions) {
  const [state, setState] = useState<SearchState>(NOTHING);
  const latest = useRef(state);
  latest.current = state;
  const turn = useRef(0);
  const active = useRef<string | null>(null);
  const wanted = options.scope?.length === 0 ? "" : query.trim();

  const run = useCallback(
    async (cursor: string | null) => {
      const mine = ++turn.current;
      if (active.current) void cancelSearch(active.current).catch(() => undefined);
      const queryId = `${Date.now()}-${mine}`;
      active.current = queryId;
      const baseHits = cursor ? latest.current.hits : [];
      let streamedHits: ExactHit[] = [];
      setState((previous) => ({ ...previous, isBusy: true, failure: undefined }));
      try {
        await searchStream(queryId, wanted, PAGE_SIZE, cursor, options, (event) => {
          if (mine !== turn.current) return;
          if (event.kind === "batch") {
            streamedHits = mergeSearchHits(streamedHits, event.hits);
            setState((previous) => ({ ...previous, hits: mergeSearchHits(baseHits, streamedHits), answered: wanted, isBusy: true }));
          } else if (event.kind === "complete") {
            setState(() => ({ hits: mergeSearchHits(baseHits, event.answer.data), answered: wanted, isBusy: false, meta: event.answer.meta, warnings: event.answer.warnings }));
            onRead(event.answer.meta);
          } else {
            setState((previous) => ({ ...previous, isBusy: false }));
          }
        });
      } catch (reason) {
        if (mine !== turn.current) return;
        setState((previous) => ({ ...(cursor ? previous : NOTHING), answered: wanted, isBusy: false, failure: toFailure(reason) }));
      } finally {
        if (active.current === queryId) active.current = null;
      }
    },
    [wanted, onRead, options],
  );

  useEffect(() => {
    if (!wanted) {
      if (active.current) void cancelSearch(active.current).catch(() => undefined);
      active.current = null;
      turn.current += 1;
      setState(NOTHING);
      return;
    }
    const timer = window.setTimeout(() => void run(null), TYPING_PAUSE_MS);
    return () => {
      clearTimeout(timer);
      if (active.current) void cancelSearch(active.current).catch(() => undefined);
    };
  }, [wanted, run]);

  const next = state.meta?.page?.next_cursor ?? null;
  return { ...state, retry: () => void run(null), more: next && !state.isBusy ? () => void run(next) : undefined };
}
