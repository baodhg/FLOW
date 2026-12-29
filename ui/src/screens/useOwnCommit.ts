import { useState } from "react";
import { failureReason } from "../core";
import type { CommitPlan } from "../localChanges";
import type { DiffSource } from "../sessionDiff";
import { ownChanges } from "./ownChanges";
import type { LocalChangesState } from "./useLocalChanges";
import { t } from "../language";
import { sessionNumber } from "../format";

export interface OwnCommit {
  name: string;
  isBusy: boolean;
  foreign: string[];
  left: string[];
  problem?: string;
  commit: (plan?: CommitPlan, withForeign?: boolean) => Promise<boolean>;
  plan?: CommitPlan;
  commitAll: () => Promise<boolean>;
  dismiss: () => void;
}

interface Outcome {
  foreign: string[];
  left: string[];
  problem?: string;
  plan?: CommitPlan;
  isDone?: boolean;
}

const NOTHING: Outcome = { foreign: [], left: [] };

export function useOwnCommit(state: LocalChangesState, source: DiffSource, guessed: string[]): OwnCommit | undefined {
  const [isBusy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState(NOTHING);
  const { data } = state;
  if (!source.isTracked) return;
  const name = `${source.name} ${sessionNumber(source.id)}`;
  const run = async (plan: CommitPlan, withForeign: boolean): Promise<Outcome> => {
    if (!data) return NOTHING;
    const { picks, left, foreign } = await ownChanges(source, data, guessed);
    if (foreign.length > 0 && !withForeign) return { foreign, left: [], plan };
    if (!(plan.amend && state.message.trim()) && picks.length === 0 && data.staged.files.length + data.staged.omitted.length === 0) return { ...NOTHING, problem: t("noUncommittedLinesLeftByName", { name }) };
    return (await state.commit(picks, plan)) ? { foreign: [], left, isDone: true } : NOTHING;
  };
  const commit = async (plan: CommitPlan = {}, withForeign = false) => {
    setBusy(true);
    setOutcome(NOTHING);
    const next = await run(plan, withForeign).catch((error: unknown): Outcome => ({ ...NOTHING, problem: failureReason(error) }));
    setOutcome(next);
    setBusy(false);
    return !!next.isDone;
  };
  const { foreign, left, problem, plan } = outcome;
  return { foreign, left, problem, plan, name, isBusy, commit, commitAll: () => commit(plan, true), dismiss: () => setOutcome(NOTHING) };
}
