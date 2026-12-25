import { useCallback, useEffect, useRef, useState } from "react";
import { markInboxRead, toFailure, watchInbox } from "../core";
import type { Failure, InboxItem, InboxState } from "../core";
import { arrivals, unreadIds } from "../inbox";
import { useStable } from "./useStable";

const MAX_TOASTS = 3;
const NOTHING: InboxState = { items: [], dropped: 0, problems: [] };

export function useInbox(isWatched: (item: InboxItem) => boolean) {
  const [state, setState] = useState(NOTHING);
  const [toasts, setToasts] = useState<InboxItem[]>([]);
  const [failure, setFailure] = useState<Failure>();
  const before = useRef<InboxItem[]>(undefined);

  const markRead = useCallback(async (ids: number[]) => {
    if (ids.length === 0) return;
    try {
      await markInboxRead(ids);
      setFailure(undefined);
    } catch (reason) {
      setFailure(toFailure(reason));
    }
  }, []);

  const receive = useStable((next: InboxState) => {
    const fresh = arrivals(before.current, next.items);
    before.current = next.items;
    setState(next);
    const unread = new Set(unreadIds(next.items));
    setToasts((shown) => [...shown.filter(({ id }) => unread.has(id)), ...fresh.filter((item) => !isWatched(item))].slice(-MAX_TOASTS));
    void markRead(fresh.filter(isWatched).map(({ id }) => id));
  });

  useEffect(() => {
    watchInbox(receive).catch((reason: unknown) => setFailure(toFailure(reason)));
  }, []);

  const dismiss = useCallback((id: number) => setToasts((shown) => shown.filter((item) => item.id !== id)), []);
  const problems = [...(failure ? [failure.error] : []), ...state.problems];
  return { items: state.items, dropped: state.dropped, problems, toasts, dismiss, markRead };
}

export type InboxFeed = ReturnType<typeof useInbox>;
