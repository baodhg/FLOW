import { useCallback, useEffect, useMemo, useState } from "react";
import { failureReason, readVersion } from "../core";
import type { DiffFile, FileVersion } from "../core";
import { FOLD_STEP, fitsFile, reveal } from "../expandDiff";
import type { Expansion, FoldEdge } from "../expandDiff";
import type { DiffFolds } from "../kit";
import type { ReviewFile } from "./reviewFile";
import { labels, t } from "../language.ts";

export interface Expansions {
  of: (file: DiffFile) => Expansion | undefined;
  open: (file: DiffFile, version: FileVersion, fold: number, edge: FoldEdge) => void;
  problem?: string;
}


export function useExpansions(worktree: string | undefined): Expansions {
  const [known, setKnown] = useState<{ all: WeakMap<DiffFile, Expansion> }>({ all: new WeakMap() });
  const [problem, setProblem] = useState<string>();
  useEffect(() => setProblem(undefined), [worktree]);
  const of = useCallback((file: DiffFile) => known.all.get(file), [known]);
  const open = useCallback((file: DiffFile, version: FileVersion, fold: number, edge: FoldEdge) => {
    if (worktree === undefined) return;
    const read = async (): Promise<Expansion> => {
      const { lines } = (await readVersion(worktree, file.path, version)).data;
      if (!fitsFile(file, lines)) throw new Error(t("fileChangedAfterTheDiffWas"));
      return { lines, opened: new Set() };
    };
    const before = known.all.get(file);
    void (before ? Promise.resolve(before) : read()).then((expansion) => {
      known.all.set(file, reveal(file, known.all.get(file) ?? expansion, fold, edge));
      setKnown({ all: known.all });
      setProblem(undefined);
    }).catch((error: unknown) => setProblem(failureReason(error)));
  }, [worktree, known]);
  return useMemo(() => ({ of, open, problem }), [of, open, problem]);
}

const EDGES = labels({ up: "above", down: "below", all: "hiddenUseExpansions" });

export const foldsOf = ({ source, hidden }: Pick<ReviewFile, "source" | "hidden">, version: FileVersion, expansions: Expansions): DiffFolds => ({
  hidden,
  step: FOLD_STEP,
  label: (lines, edge) => t("showCountLinesEdge", { count: lines, edge: EDGES[edge] }),
  onOpen: (fold, edge) => expansions.open(source, version, fold, edge),
});
