import { useCallback, useEffect, useMemo, useState } from "react";
import { failureReason, readFileDiff } from "../core";
import type { DiffReport, FileVersion, OmittedFile } from "../core";
import { isLoadable, withLoaded } from "../omitted";

interface Sides {
  before: FileVersion | null;
  after: FileVersion;
  ignoresWhitespace?: boolean;
}

export interface HiddenFiles {
  report: DiffReport | undefined;
  waiting: OmittedFile[];
  has: (path: string) => boolean;
  isLoading: (path: string) => boolean;
  load: (path: string) => void;
  problem?: string;
}

export function useHiddenFiles(worktree: string | undefined, report: DiffReport | undefined, { before, after, ignoresWhitespace = false }: Sides, place: string): HiddenFiles {
  const [wanted, setWanted] = useState<{ place: string; paths: string[] }>({ place, paths: [] });
  const [found, setFound] = useState<{ place: string; reads: Map<string, DiffReport>; problems: Map<string, string> }>();
  const paths = wanted.place === place ? wanted.paths : [];
  const asked = JSON.stringify([worktree, before, after, ignoresWhitespace, paths]);
  useEffect(() => {
    if (worktree === undefined || !report || paths.length === 0) return;
    let isCurrent = true;
    const reads = new Map<string, DiffReport>();
    const problems = new Map<string, string>();
    const listed = paths.filter((path) => report.omitted.some((item) => item.path === path));
    void Promise.all(listed.map((path) => readFileDiff(worktree, path, before, after, ignoresWhitespace).then(
      ({ data }) => reads.set(path, data),
      (error: unknown) => problems.set(path, failureReason(error)),
    ))).then(() => isCurrent && setFound({ place, reads, problems }));
    return () => {
      isCurrent = false;
    };
  }, [report, asked, wanted]);
  const known = found?.place === place ? found : undefined;
  const load = useCallback((path: string) => setWanted((all) => {
    const paths = all.place === place ? all.paths : [];
    return { place, paths: [...paths.filter((item) => item !== path), path] };
  }), [place]);
  const merged = useMemo(() => report && (known ? withLoaded(report, known.reads) : report), [report, known]);
  const waiting = useMemo(() => (report?.omitted ?? []).filter((item) => isLoadable(item) && !known?.reads.has(item.path)), [report, known]);
  const problem = known && [...known.problems.values()][0];
  return {
    report: merged,
    waiting,
    has: (path) => !!known?.reads.has(path),
    isLoading: (path) => paths.includes(path) && !known?.reads.has(path) && !known?.problems.has(path),
    load,
    problem,
  };
}
