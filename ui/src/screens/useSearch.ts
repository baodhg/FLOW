import { useCallback, useEffect, useRef, useState } from "react";
import { search, toFailure } from "../core";
import type { ExactHit, Failure, Meta, SearchOptions, Success } from "../core";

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
  const turn = useRef(0);
  const wanted = options.scope?.length === 0 ? "" : query.trim();

  const run = useCallback(
    async (cursor: string | null) => {
      const mine = ++turn.current;
      setState((previous) => ({ ...previous, isBusy: true, failure: undefined }));
      try {
        const answer = await search(wanted, PAGE_SIZE, cursor, options);
        if (mine !== turn.current) return;
        setState((previous) => ({
          hits: cursor ? [...previous.hits, ...answer.data] : answer.data,
          answered: wanted,
          isBusy: false,
          meta: answer.meta,
          warnings: answer.warnings,
        }));
        onRead(answer.meta);
      } catch (reason) {
        if (mine !== turn.current) return;
        setState((previous) => ({ ...(cursor ? previous : NOTHING), answered: wanted, isBusy: false, failure: toFailure(reason) }));
      }
    },
    [wanted, onRead, options],
  );

  useEffect(() => {
    if (!wanted) {
      turn.current += 1;
      setState(NOTHING);
      return;
    }
    const timer = window.setTimeout(() => void run(null), TYPING_PAUSE_MS);
    return () => clearTimeout(timer);
  }, [wanted, run]);

  const next = state.meta?.page?.next_cursor ?? null;
  return { ...state, retry: () => void run(null), more: next && !state.isBusy ? () => void run(next) : undefined };
}
