import { useEffect, useMemo, useState } from "react";
import type { Meta, WorktreeList } from "../core";
import { LOOSE } from "../kit";
import type { ScopeRepo } from "../kit";
import { branchName } from "./ReviewContext";
import type { Answer } from "./useReview";
import { useSearch } from "./useSearch";
import { useStable } from "./useStable";

export type SearchToggle = "case" | "word" | "regex";
const ROOT = ".";

export function scopeRepos({ worktrees, unreadable }: WorktreeList): ScopeRepo[] {
  const known = worktrees
    .filter((item) => item.id !== null)
    .map((item) => {
      const isMain = item === worktrees.find(({ repository }) => repository === item.repository);
      return { id: item.id!, name: isMain ? item.repository : item.path.split("/").at(-1)!, folder: item.repository, origin: item.repository, branch: branchName(item), files: 0 };
    });
  return [...known, ...unreadable.map(({ path, reason }) => ({ id: path, name: path.split("/").at(-1)!, files: 0, error: reason }))];
}

export function useCodeSearch(root: string | undefined, trees: Answer<WorktreeList>, initial: Record<SearchToggle, boolean>, onRead: (meta: Meta) => void, onOpen: (path: string, owner: string) => void) {
  const list = trees.data;
  const [query, setQuery] = useState("");
  const [toggles, setToggles] = useState(initial);
  const [selections, setSelections] = useState(() => new Map<string, Set<string>>());
  const chosen = root ? selections.get(root) : undefined;
  const setScope = (ids: Set<string>) => {
    if (root) setSelections((all) => new Map(all).set(root, ids));
  };
  const [current, setCurrent] = useState(-1);
  const repos = useMemo(() => (list ? scopeRepos(list) : []), [list]);
  const hasLoose = list !== undefined && !list.worktrees.some(({ id }) => id === ROOT);

  const scope = useMemo(() => {
    const readable = repos.filter((repo) => !repo.error).map(({ id }) => id);
    const usual = [...readable.filter((id) => list?.worktrees.find((item) => item.repository === list.worktrees.find((other) => other.id === id)!.repository)?.id === id), ...(hasLoose ? [LOOSE] : [])];
    return chosen ? new Set([...chosen].filter((id) => id === LOOSE ? hasLoose : readable.includes(id))) : new Set(usual);
  }, [list, repos, chosen, hasLoose]);

  const names = JSON.stringify([...scope].map((id) => (id === LOOSE ? ROOT : id)).sort());
  const options = useMemo(() => ({ ...toggles, scope: list ? (JSON.parse(names) as string[]) : null }), [toggles, names, list === undefined]);
  const found = useSearch(root, query, onRead, options);
  const { hits, answered, more } = found;

  useEffect(() => setCurrent(-1), [root, answered, options]);

  const select = useStable((index: number) => {
    const hit = hits[index];
    if (!hit) return;
    setCurrent(index);
    onOpen(hit.path, hit.repository);
  });
  const step = useStable((delta: number) => {
    if (hits.length === 0) return;
    if (current + delta >= hits.length && more) return more();
    select(current < 0 ? (delta > 0 ? 0 : hits.length - 1) : (current + delta + hits.length) % hits.length);
  });

  return useMemo(
    () => ({
      ...found,
      scopeReady: !!list,
      failure: trees.failure ?? found.failure,
      retry: trees.failure ? trees.reload : found.retry,
      query,
      setQuery,
      toggles,
      toggle: (key: SearchToggle) => setToggles((all) => ({ ...all, [key]: !all[key] })),
      repos,
      hasLoose,
      scope,
      setScope,
      current,
      select,
      step,
    }),
    [root, trees.failure, trees.reload, found.hits, found.answered, found.isBusy, found.failure, found.meta, found.warnings, query, toggles, repos, hasLoose, scope, current],
  );
}

export type CodeSearchState = ReturnType<typeof useCodeSearch>;
