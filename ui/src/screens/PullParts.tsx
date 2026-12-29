import type { ReactNode } from "react";
import { failureReason } from "../core";
import type { CheckState, CheckStep, PullRequest, PullRequests } from "../core";
import { CheckIcon, CloseIcon, MergeIcon, MinusIcon, PullClosedIcon, PullDraftIcon, PullRequestIcon, StopIcon } from "../kit";
import { CHECK_LABELS, STATE_LABELS, checkProgress, phaseOf, secondsOf, sortChecks } from "../pullRequest";
import type { PullPhase } from "../pullRequest";
import type { Watched } from "../pullWatch";
import "./pullDialog.css";

const CHECK_ICONS: Record<CheckState, ReactNode> = { failed: <CloseIcon />, running: <i className="pr-dot" />, queued: <i className="pr-dot pr-queued" />, cancelled: <StopIcon />, passed: <CheckIcon />, skipped: <MinusIcon /> };
const PHASE_ICONS: Record<PullPhase, ReactNode> = { draft: <PullDraftIcon />, open: <PullRequestIcon />, merged: <MergeIcon />, closed: <PullClosedIcon /> };

export function CheckMark({ state }: { state: CheckState }) {
  return <span className="pr-mark" data-state={state} role="img" aria-label={CHECK_LABELS[state]} data-tip={CHECK_LABELS[state]}>{CHECK_ICONS[state]}</span>;
}

export function PhaseMark({ pull }: { pull: PullRequest }) {
  const phase = phaseOf(pull);
  return <span className="pr-icon" role="img" data-state={phase} aria-label={STATE_LABELS[phase]} data-tip={STATE_LABELS[phase]}>{PHASE_ICONS[phase]}</span>;
}

export function Progress({ pull }: { pull: PullRequest }) {
  const progress = checkProgress(pull.checks);
  return progress && <span className="pr-progress" data-tip={sortChecks(pull.checks).map((check) => `${check.name}: ${CHECK_LABELS[check.state]}`).join("\n")}><CheckMark state={progress.state} />{progress.text}</span>;
}

export function Took({ run }: { run: CheckStep }) {
  const seconds = secondsOf(run);
  return seconds === undefined ? null : <time>{seconds >= 60 ? `${Math.floor(seconds / 60)}m ${seconds % 60}s` : `${seconds}s`}</time>;
}

export function PullRow({ watched: { value, failure }, onOpen }: { watched: Watched<PullRequests | null>; onOpen: () => void }) {
  const pull = value?.latest;
  const reason = failure === undefined ? undefined : failureReason(failure);
  if (!pull && !reason) return null;
  return (
    <button type="button" className="lc-pull" aria-haspopup="dialog" onClick={onOpen}>
      {pull ? <><PhaseMark pull={pull} /><span>#{pull.number}</span><Progress pull={pull} /><b data-tip-overflow="">{pull.title}</b></> : <><PullRequestIcon /><span>Pull request</span></>}
      {reason && <span role="img" aria-label={reason} data-tip={reason}>—</span>}
    </button>
  );
}
