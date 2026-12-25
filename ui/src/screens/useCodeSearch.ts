import { useEffect, useMemo, useState } from "react";
import type { Meta, WorktreeList } from "../core";
import { LOOSE } from "../kit";
import type { ScopeRepo } from "../kit";
import { branchName } from "./ReviewContext";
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

export function useCodeSearch(list: WorktreeList | undefined, initial: Record<SearchToggle, boolean>, onRead: (meta: Meta) => void, onOpen: (path: string, owner: string) => void) {
  const [query, setQuery] = useState("");
  const [toggles, setToggles] = useState(initial);
  const [chosen, setChosen] = useState<Set<string>>();
  const [current, setCurrent] = useState(-1);
  const repos = useMemo(() => (list ? scopeRepos(list) : []), [list]);
  const hasLoose = list !== undefined && !list.worktrees.some(({ id }) => id === ROOT);

  const scope = useMemo(() => {
    const readable = repos.filter((repo) => !repo.error).map(({ id }) => id);
    const usual = [...readable.filter((id) => list?.worktrees.find((item) => item.repository === list.worktrees.find((other) => other.id === id)!.repository)?.id === id), ...(hasLoose ? [LOOSE] : [])];
    return chosen ? new Set([...chosen].filter((id) => id === LOOSE || readable.includes(id))) : new Set(usual);
  }, [list, repos, chosen, hasLoose]);

  const names = JSON.stringify([...scope].map((id) => (id === LOOSE ? ROOT : id)).sort());
  const options = useMemo(() => ({ ...toggles, scope: list ? (JSON.parse(names) as string[]) : null }), [toggles, names, list === undefined]);
  const found = useSearch(query, onRead, options);
  const { hits, answered, more } = found;

  useEffect(() => setCurrent(-1), [answered, options]);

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
      query,
      setQuery,
      toggles,
      toggle: (key: SearchToggle) => setToggles((all) => ({ ...all, [key]: !all[key] })),
      repos,
      hasLoose,
      scope,
      setScope: setChosen,
      current,
      select,
      step,
    }),
    [found.hits, found.answered, found.isBusy, found.failure, found.meta, found.warnings, query, toggles, repos, hasLoose, scope, current],
  );
}

export type CodeSearchState = ReturnType<typeof useCodeSearch>;
