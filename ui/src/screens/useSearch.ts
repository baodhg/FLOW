import { useCallback, useLayoutEffect, useMemo, useRef, useState } from "react";
import { cancelSearch, searchStream, toFailure } from "../core";
import type { ExactHit, Failure, Meta, SearchOptions, Success } from "../core";
import { mergeSearchHits, searchRequest } from "../searchHits";

const PAGE_SIZE = 50;
const TYPING_PAUSE_MS = 200;

interface SearchState {
  request?: ReturnType<typeof searchRequest>;
  hits: ExactHit[];
  answered: string;
  isBusy: boolean;
  meta?: Meta;
  warnings: Success<ExactHit[]>["warnings"];
  failure?: Failure;
}

const NOTHING: SearchState = { hits: [], answered: "", isBusy: false, warnings: [] };

export function useSearch(root: string | undefined, query: string, onRead: (meta: Meta) => void, options: SearchOptions) {
  const wanted = query.trim();
  const request = useMemo(() => searchRequest(root, wanted, options), [root, wanted, options]);
  const [result, setState] = useState<SearchState>(NOTHING);
  const state = result.request === request ? result : NOTHING;
  const turn = useRef(0);
  const active = useRef<string | null>(null);

  const run = useCallback(
    async (cursor: string | null, baseHits: ExactHit[] = []) => {
      if (!request) return;
      const mine = ++turn.current;
      if (active.current) void cancelSearch(active.current).catch(() => undefined);
      const queryId = `${Date.now()}-${mine}`;
      active.current = queryId;
      let streamedHits: ExactHit[] = [];
      setState((previous) => ({ ...(cursor ? previous : NOTHING), request, isBusy: true, failure: undefined }));
      try {
        await searchStream(queryId, request.query, PAGE_SIZE, cursor, request.options, (event) => {
          if (mine !== turn.current) return;
          if (event.kind === "batch") {
            streamedHits = mergeSearchHits(streamedHits, event.hits);
            setState((previous) => ({ ...previous, hits: mergeSearchHits(baseHits, streamedHits), answered: request.query, isBusy: true }));
          } else if (event.kind === "complete") {
            setState({ request, hits: mergeSearchHits(baseHits, event.answer.data), answered: request.query, isBusy: false, meta: event.answer.meta, warnings: event.answer.warnings });
            onRead(event.answer.meta);
          } else {
            setState((previous) => ({ ...previous, isBusy: false }));
          }
        });
      } catch (reason) {
        if (mine !== turn.current) return;
        setState((previous) => ({ ...(cursor ? previous : NOTHING), request, answered: request.query, isBusy: false, failure: toFailure(reason) }));
      } finally {
        if (active.current === queryId) active.current = null;
      }
    },
    [request, onRead],
  );

  useLayoutEffect(() => {
    if (!request) return;
    const timer = window.setTimeout(() => void run(null), TYPING_PAUSE_MS);
    return () => {
      clearTimeout(timer);
      turn.current += 1;
      if (active.current) void cancelSearch(active.current).catch(() => undefined);
      active.current = null;
    };
  }, [request, run]);

  const next = state.meta?.page?.next_cursor ?? null;
  return { ...state, retry: () => void run(null), more: next && !state.isBusy ? () => void run(next, state.hits) : undefined };
}
