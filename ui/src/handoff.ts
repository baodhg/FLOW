import { takesInput } from "./activity.ts";
import { SHA } from "./branchTrail.ts";
import type { AgentRequest } from "./agentWorkflow";
import type { AgentFamily, AgentSession, BranchStatus, ConfiguredAgent } from "./core";
import { t } from "./language.ts";

export interface Handoff {
  version: 1;
  task: { id: string; goal: string; status: "in_progress" | "blocked" | "done" };
  source: { agent: string; project: string; worktree: string; branch: string; commit: string; state: string };
  decisions: string[];
  constraints: string[];
  completed: string[];
  in_progress: string[];
  pending: string[];
  files: string[];
  attempts: string[];
  verification: { check: string; result: string; reference: string }[];
  unknowns: string[];
  omissions: string[];
  next: string;
}

export interface HandoffRead {
  document: Handoff;
  target: string | null;
}

type Observation = Pick<BranchStatus, "worktree" | "current" | "changed_files" | "error" | "files_error">;

export function handoffEvidence({ target, document }: HandoffRead, status?: Observation) {
  const { source, verification } = document;
  const current = status?.current;
  const head = status && !status.error && !status.files_error && status.worktree === target &&
    current && current.branch === source.branch && SHA.test(current.head) ? current.head : undefined;
  const compare = (commit: string) => {
    if (!head || head.length !== commit.length || !SHA.test(commit)) return "unknown";
    return head === commit ? "same" : "different";
  };
  return {
    head,
    dirty: !!head && !!status && status.changed_files > 0,
    source: compare(source.commit),
    checks: verification.map(({ reference }) => reference.startsWith("commit:") ? compare(reference.slice(7)) : "unknown"),
  } as const;
}

export interface HandoffContext {
  origin: AgentSession;
  treeId: string;
  snapshot: HandoffRead;
  omissions: string[];
}

type Installed = Pick<ConfiguredAgent, "name" | "family" | "provider" | "enabled" | "program_found">;

const checkpointSupport: Record<AgentFamily, boolean> = {
  claude: true,
  codex: true,
  opencode: false,
  agy: false,
};

export function supportsHandoff({ family }: Pick<AgentSession, "family">) {
  return family != null && checkpointSupport[family] === true;
}

export function acceptsHandoff(origin: AgentSession, snapshot: HandoffRead) {
  return supportsHandoff(origin) && snapshot.target === origin.worktree && snapshot.document.source.branch === origin.branch && !!origin.branch;
}

export function reportedChecks(record: Handoff) {
  return record.verification.map(({ check, result, reference }) => [check, result, reference].join(" — "));
}

export function handoffDraft(origin: AgentSession, treeId: string, snapshot: HandoffRead) {
  if (!supportsHandoff(origin)) throw new Error("This agent does not support checkpoint handoff");
  if (!acceptsHandoff(origin, snapshot)) throw new Error("The handoff belongs to a different branch or worktree");
  const { task, source, completed, in_progress, pending, decisions, constraints, attempts, unknowns, files, omissions, next } = snapshot.document;
  const block = (label: string, lines: string[]) => ({ worktree: origin.worktree, label, lines, first: 1 });
  const entries = (name: string, lines: string[]) => lines.map((line) => name + ": " + line);
  const details = [
    t("taskIdStatus", { id: task.id, status: task.status }),
    t("goalGoal", { goal: task.goal }),
    t("sourceSource", { source: [source.agent, source.project, source.worktree, source.branch, source.commit, source.state].join(" / ") }),
    ...entries(t("done"), completed),
    ...entries(t("inProgress"), in_progress),
    ...entries(t("remaining"), pending),
    t("nextStepNext", { next }),
    ...entries(t("decisions"), decisions),
    ...entries(t("constraints"), constraints),
    ...entries(t("attempts"), attempts),
    ...entries(t("agentReports"), reportedChecks(snapshot.document)),
    ...entries(t("unknown"), unknowns),
  ];
  const attachments = [];
  for (let start = 0; start < details.length; start += 80) {
    attachments.push(block(start === 0 ? t("handoff") : t("handoffPart", { part: 1 + start / 80 }), details.slice(start, start + 80)));
  }
  if (files.length) attachments.push({ ...block(t("fileNames"), files), listsFiles: true as const });
  return {
    worktree: origin.worktree,
    instruction: t("checkTheCurrentStateAgainAnd"),
    attachments,
    handoff: { origin, treeId, snapshot, omissions },
  } satisfies AgentRequest;
}

function matches(session: AgentSession, expected: AgentSession) {
  return session.id === expected.id && session.worktree === expected.worktree && session.branch === expected.branch &&
    session.name === expected.name && session.provider === expected.provider && session.family === expected.family;
}

export function recipientState(recipient: AgentSession | undefined, available: AgentSession[], sessions: AgentSession[]) {
  const selected = recipient && available.find((session) => matches(session, recipient));
  if (!recipient || selected) return { selected, unavailable: undefined };
  const current = sessions.find((session) => session.id === recipient.id);
  const closed = !current || ["exited", "stopped", "failed"].includes(current.state);
  return { selected, unavailable: { agent: recipient, reason: closed ? t("closed") : t("noLongerEligible") } };
}

export function receivers<T extends AgentSession>(request: AgentRequest, sessions: T[], installed: Installed[]) {
  if (!request.handoff) return sessions;
  const { origin, snapshot } = request.handoff;
  if (!acceptsHandoff(origin, snapshot) || !sessions.some((s) => matches(s, origin))) return [];
  return sessions.filter((s) => s.id !== origin.id && s.worktree === origin.worktree && s.branch === origin.branch &&
    s.has_started && takesInput(s) && supportsHandoff(s) && installed.some((agent) =>
      agent.enabled && agent.program_found && agent.name === s.name && agent.provider === s.provider && agent.family === s.family));
}

export function verifyHandoff(request: AgentRequest, target: AgentSession, current: HandoffRead, sessions: AgentSession[], installed: Installed[]) {
  if (JSON.stringify(current) !== JSON.stringify(request.handoff?.snapshot)) {
    throw new Error("Handoff or worktree changed. Reopen the handoff before sending");
  }
  if (!receivers(request, sessions, installed).some((s) => matches(s, target))) {
    throw new Error("Source or destination no longer matches the chosen sessions");
  }
}

export function handoffRoute(origin: AgentSession, snapshot: HandoffRead, choices: { id: string | null; kind: string; path: string; branch: string | null }[]) {
  const tree = choices.find((item) => item.kind === "git" && item.path === snapshot.target && item.branch === snapshot.document.source.branch);
  return {
    currentBranch: choices.find((item) => item.kind === "git" && item.path === origin.worktree)?.branch || undefined,
    allowed: tree?.id != null && acceptsHandoff(origin, snapshot),
    open: tree && tree.path !== origin.worktree ? tree.id ?? undefined : undefined,
  };
}
