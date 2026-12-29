import { useCallback, useMemo } from "react";
import { failureReason, readCommitAgents } from "../core";
import { count } from "../format";
import { outgoingCount } from "../gitBranches";
import { t } from "../language";
import type { Peer } from "../sessionDiff";
import { Credit } from "./Credit";
import "./outgoing.css";
import type { LocalChangesState } from "./useLocalChanges";
import { useAnswer } from "./useReview";

export function Outgoing({ state, agents }: { state: LocalChangesState; agents: Peer[] }) {
  const { worktree, branches } = state;
  const commits = branches?.push_target ? branches.outgoing?.commits ?? [] : [];
  const ids = commits.map(({ id }) => id).join(" ");
  const credits = useAnswer(useCallback(() => readCommitAgents(worktree, ids ? ids.split(" ") : []), [worktree, ids]));
  const credit = useMemo(() => new Map(credits.data?.map((item) => [item.commit, item])), [credits.data]);
  if (!branches || commits.length === 0) return null;
  const { omitted } = branches.outgoing!;
  return (
    <section className="lc-outgoing" aria-label="Outgoing">
      <div className="lc-title"><b>Outgoing</b><em>{count(outgoingCount(branches))}</em></div>
      {credits.failure !== undefined && <p className="lc-problem" role="alert">{failureReason(credits.failure)}</p>}
      <ul>
        {commits.map(({ id, subject }) => <li key={id}><code>{id.slice(0, 7)}</code><b data-tip-overflow="">{subject}</b>{credits.data && <Credit found={credit.get(id)} agents={agents} isShort isAlwaysShown />}</li>)}
      </ul>
      {omitted > 0 && <p className="lc-empty">{t("countMoreCommits", { count: count(omitted) })}</p>}
    </section>
  );
}
