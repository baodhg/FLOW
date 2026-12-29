import { useState } from "react";
import { failureReason } from "../core";
import type { DiffSource } from "../sessionDiff";
import { ownChanges } from "./ownChanges";
import type { LocalChangesState } from "./useLocalChanges";

export interface OwnCommit {
  name: string;
  isBusy: boolean;
  foreign: string[];
  left: string[];
  problem?: string;
  commit: (withForeign?: boolean) => void;
  dismiss: () => void;
}

interface Outcome {
  foreign: string[];
  left: string[];
  problem?: string;
}

const NOTHING: Outcome = { foreign: [], left: [] };

export function useOwnCommit(state: LocalChangesState, source: DiffSource, guessed: string[]): OwnCommit | undefined {
  const [isBusy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState(NOTHING);
  const { data } = state;
  if (!source.isTracked) return;
  const name = `${source.name} #${source.id}`;
  const run = async (withForeign: boolean): Promise<Outcome> => {
    if (!data) return NOTHING;
    const { picks, left, foreign } = await ownChanges(source, data, guessed);
    if (foreign.length > 0 && !withForeign) return { foreign, left: [] };
    if (picks.length === 0 && data.staged.files.length + data.staged.omitted.length === 0) return { ...NOTHING, problem: `Không còn dòng chưa commit của ${name}` };
    return (await state.commit(picks)) ? { foreign: [], left } : NOTHING;
  };
  const commit = (withForeign = false) => {
    setBusy(true);
    setOutcome(NOTHING);
    run(withForeign).catch((error: unknown) => ({ ...NOTHING, problem: failureReason(error) })).then((next) => {
      setOutcome(next);
      setBusy(false);
    });
  };
  return { ...outcome, name, isBusy, commit, dismiss: () => setOutcome(NOTHING) };
}
