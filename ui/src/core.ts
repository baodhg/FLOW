import type { HandoffRead } from "./handoff";
import type { AskEvent } from "./ask";
import type { ModelState } from "./modelState";
import type { UsageCommands } from "./agentUsage.ts";
import type { ErrorBody, Hit } from "./kit";
import type { McpChange, McpCommands } from "./mcpServers";
import type { HarnessStatus } from "./projectStatus";

export interface OpenedFolder {
  name: string;
  path: string;
}

export interface OpenedFile {
  path: string;
  lines: string[];
  redacted_lines: number;
}

export type AgentFamily = "claude" | "codex" | "opencode" | "agy";

export type AgentSpeed = "inherit" | "standard" | "fast";

export type ModelOption = {
  id: string;
  display_name: string | null;
  resolved_id: string | null;
  efforts: string[] | null;
  default_effort: string | null;
  service_tiers: string[] | null;
  default_service_tier: string | null;
  fast_mode: boolean | null;
  auto_mode: boolean | null;
};

export interface ProviderCapabilities {
  model: string | null;
  verified: boolean;
  efforts: string[];
  speeds: AgentSpeed[];
  permissions: Permission[];
  discovery: "none" | "program" | "model_server";
  discovery_recovery: "none" | "manual" | "manual_backoff";
  resume: boolean;
}

export interface ConfiguredAgent {
  capabilities?: ProviderCapabilities;
  name: string;
  provider: string;
  family: AgentFamily | null;
  enabled: boolean;
  program_found: boolean;
  program: string;
  default_program: string | null;
  command_line: string;
  model: string | null;
  effort: string | null;
  permission: Permission | null;
  arguments: string[];
  environment: string[];
  choices: { models: string[]; model_options?: ModelOption[]; efforts: string[] } | null;
  speed?: AgentSpeed;
  selection_error?: string | null;
  account?: { state: "signed_in" | "signed_out" | "timeout" | "unavailable" | "invalid_response"; plan: string | null } | null;
  model_listing?: "listed" | "not_listed" | null;
  model_catalog_source: string;
  model_catalog_refreshed_at_ms: number | null;
  model_catalog_error: string | null;
  added: { choice: AgentChoice; text: string }[];
  set_by_arguments: AgentChoice[];
  is_unrestricted: boolean;
  desk_sandbox: string | null;
  dropped_arguments: string[];
  replaced_environment: string[];
  ignored_project_files: string[];
}

export type Permission = "ask" | "auto" | "full_access";
export type AgentChoice = "permission" | "model" | "effort";

export interface EnvironmentChange {
  name: string;
  value: string | null;
}

export type AgentChange =
  | { kind: "agent"; speed?: AgentSpeed; name: string; program: string; model: string | null; effort: string | null; permission: Permission | null; arguments: string[]; environment: EnvironmentChange[] }
  | { kind: "all_agents"; permission: Permission };

export interface AgentList {
  agents: ConfiguredAgent[];
  permission: Permission;
  path_error: ErrorBody | null;
}

export interface WorktreeCommand {
  terminal: number;
  state: "running" | "done" | "failed" | "stopped" | "timed_out";
  exit_code: number | null;
}

export interface RecoveryAdvice {
  action: "retry_launch" | "review_launch" | "inspect_session" | "review_failure";
  retry_delays_seconds: readonly number[];
  requires_confirmation: boolean;
}

export interface RuntimeDiagnosis {
  activity: "computing" | "busy_without_progress" | "recent_activity" | "quiet"
    | "waiting_for_input" | "turn_done" | "stall_suspected" | "output_closed" | "unknown";
  sustained_cpu: boolean | null;
  sustained_memory: boolean;
}

export interface AgentHealth {
  runtime?: RuntimeDiagnosis;
  sample_count: number;
  stall_after_seconds: number;
  status: "active" | "quiet" | "working" | "long_running" | "waiting_for_input"
    | "turn_done" | "stall_suspected" | "output_closed" | "unknown";
  quiet_seconds: number | null;
  hook_age_seconds: number | null;
}

export interface SessionFile { path: string; status?: DiffFile["status"] | null; added: [number, string][]; removed: [number, string][]; added_total: number; removed_total: number; outside: number; others: number[]; problem: string | null }

export interface SessionDiff {
  files: SessionFile[];
  elsewhere: { branch: string; deleted: boolean; files: SessionFile[] }[];
  branches_omitted: number;
  omitted: number;
  missed: { path: string; reason: string }[];
  missed_total: number;
}

export type SelectionOrigin = "requested" | "last_read" | "in_use";

export interface AgentSession {
  codex_stdio?: boolean;
  session_diff?: boolean;
  recovery?: RecoveryAdvice | null;
  health?: AgentHealth | null;
  id: number;
  name: string;
  provider: string;
  family: AgentFamily | null;
  branch: string;
  worktree: string;
  owns_worktree: boolean;
  state: "setup" | "running" | "waiting" | "done" | "interrupted" | "exited" | "stopped" | "failed";
  exit_code: number | null;
  running_seconds: number;
  error: string | null;
  source?: "hook" | "guess" | undefined;
  source_reason?: string | null;
  source_error?: string | null;
  question?: string | null;
  turn_error?: string | null;
  invalid_hook_lines?: number;
  has_started: boolean;
  refuses_replaced_desk?: boolean;
  setup: WorktreeCommand | null;
  archive: WorktreeCommand | null;
  agent_session_id: string | null;
  selection?: { model: string | null; effort: string | null; speed: AgentSpeed; permission: Permission | null; model_origin: SelectionOrigin; effort_origin: SelectionOrigin };
  selection_error?: string | null;
  resumed_from: string | null;
  resumed_title: string | null;
}

export interface AgentHookStatus {
  agent: "claude" | "codex";
  status: "installed" | "missing" | "error";
  error: string | null;
  paths: string[];
  limitation: string | null;
}

export interface PastSession {
  id: string;
  agent: string;
  provider: string;
  title: string;
  folder: string;
  folder_exists: boolean;
  worktree: string | null;
  branch: string | null;
  last_active_at: number;
  turns: number;
  excerpt: string | null;
}

export interface SkippedTranscript {
  path: string;
  reason: "damaged" | "too_large" | "unknown_format" | "unreadable";
  detail: string;
}

export interface PastSessionList {
  sessions: PastSession[];
  total: number;
  capped: number;
  partly_searched: number;
  elsewhere: number;
  subagents: number;
  empty: number;
  sources: { agent: string; path: string; files: number }[];
  skipped: SkippedTranscript[];
}

export interface PastTurn {
  speaker: "user" | "agent";
  text: string;
  at: number;
  omitted_characters: number;
}

export interface PastSessionPage {
  session: PastSession;
  path: string;
  turns: PastTurn[];
  earlier_turns: number;
  redacted_lines: number;
  hidden_items: number;
  unread_lines: number;
}

export interface UpdateStatus {
  enabled: boolean;
  current: string;
  checked_at_ms: number | null;
  latest: string | null;
  available: boolean;
  reason: string | null;
}

export type InboxKind = "waiting" | "done" | "failed" | "release";

export interface InboxItem {
  id: number;
  agent: string;
  family?: AgentFamily | null;
  worktree: string;
  branch: string;
  kind: InboxKind;
  version?: string;
  at: number;
  read: boolean;
  session: number | null;
}

export interface InboxState {
  items: InboxItem[];
  dropped: number;
  problems: ErrorBody[];
}

export interface InboxSettings extends Record<Exclude<InboxKind, "release">, boolean> {
  muted_worktrees: string[];
}

export interface ClosedPaths {
  closed: { path: string; is_default: boolean }[];
  opened: string[];
}

export type AgentPlace = { kind: "new_worktree"; name: string; base: string } | { kind: "here" };

export interface FolderEntry {
  name: string;
  is_folder: boolean;
  skipped: string | null;
}

export interface FolderListing {
  entries: FolderEntry[];
  omitted: number;
}

export interface FileList {
  paths: string[];
  omitted: Record<string, number>;
  capped: number;
}

export interface SearchOptions {
  case: boolean;
  word: boolean;
  regex: boolean;
  scope: string[] | null;
}

export interface WorktreeChoice {
  repository_root?: string;
  kind: "git" | "folder";
  id: string | null;
  path: string;
  repository: string;
  base_branch: string | null;
  branch: string | null;
  changed: number;
  untracked: number;
  upstream: string | null;
  is_upstream_gone: boolean;
  ahead: number;
  behind: number;
}

export interface WorktreeSetupConfig {
  setup: string | null;
  archive: string | null;
  copy: string[];
  shared: string[];
  startup: "wait" | "now";
  source: "repo" | "personal";
  approved: boolean;
}

export interface FolderChanges {
  files: ChangedFile[];
  omitted: Record<string, number>;
  capped: number;
  agents: number;
}

export interface WorktreeList {
  worktrees: WorktreeChoice[];
  unreadable: { path: string; reason: string }[];
  skipped: number;
}

export interface DiffLine {
  kind: " " | "+" | "-";
  old_line: number | null;
  new_line: number | null;
  text: string;
}

export interface DiffFile {
  path: string;
  status: "added" | "modified" | "deleted" | "renamed" | "untracked";
  old_path: string | null;
  hunks: { header: string; lines: DiffLine[] }[];
}

export interface OmittedFile {
  path: string;
  reason: string;
  status: DiffFile["status"] | null;
  added: number | null;
  removed: number | null;
}

export interface DiffReport {
  worktree: string;
  base_branch: string;
  merge_base: string;
  files: DiffFile[];
  omitted: OmittedFile[];
  redacted_lines: number;
  truncated: boolean;
}

export type PendingOperation = "merge" | "rebase" | "cherry_pick" | "revert";

export interface LocalChanges {
  branch: string | null;
  head: string | null;
  upstream: string | null;
  ahead: number;
  behind: number;
  is_pushed: boolean;
  pending: PendingOperation | null;
  rebasing: string | null;
  conflicts: string[];
  staged_revision: string | null;
  staged: DiffReport;
  unstaged: DiffReport;
  stamps: Record<string, string>;
  secrets: { path: string; is_tracked: boolean }[];
  is_settled: boolean;
}

export interface CommitAgents {
  commit: string;
  agents: number[];
  is_read: boolean;
}

export interface ConflictEnd {
  branch: string | null;
  commit: string | null;
}

export interface SideAgents {
  current: number[];
  incoming: number[];
}

export interface ConflictFile {
  path: string;
  state: "UU" | "AA" | "DU" | "UD" | "AU" | "UA" | "DD";
  is_resolved: boolean;
}

export interface ShownConflicts {
  operation: PendingOperation | null;
  current: ConflictEnd;
  incoming: ConflictEnd;
  files: ConflictFile[];
  agents: Record<string, SideAgents | undefined>;
}

export interface HunkSide {
  first_line: number | null;
  lines: string[];
}

export interface ConflictHunk {
  before: string[];
  current: HunkSide;
  incoming: HunkSide;
  after: string[];
  redacted_lines: number;
}

export interface ShownConflict {
  path: string;
  revision: string;
  hunks: ConflictHunk[];
  change: DiffReport | null;
  skipped: string | null;
  agents: SideAgents[];
}

export type Take = { kind: "current" | "incoming" | "both" } | { kind: "text"; text: string };

export type Solution = { kind: "hunks"; takes: Take[] } | { kind: "side"; side: "current" | "incoming" };

export interface Outgoing {
  branch: string;
  commit: string;
  commits: { id: string; subject: string }[];
  omitted: number;
}

export interface PushTarget {
  remote: string;
  addresses: string[];
  fetch_address: string;
}

export interface Branches {
  local: { name: string; commit: string; upstream: string | null; worktree: string | null; committed_at: number }[];
  remote: { name: string; commit: string }[];
  stashes: { commit: string; message: string; created_at: number }[];
  push_target: PushTarget | null;
  outgoing: Outgoing | null;
}

export interface Commit {
  id: string;
  parents: string[];
  author: string;
  authored_at: number;
  refs: string[];
  subject: string;
}

export interface Blame {
  commits: { id: string; author: string; authored_at: number; subject: string }[];
  lines: (number | null)[];
}

export type MergeMethod = "squash" | "merge" | "rebase";

export type CheckState = "passed" | "failed" | "running" | "queued" | "cancelled" | "skipped";

export interface CheckStep {
  name: string;
  state: CheckState;
  started_at: string | null;
  completed_at: string | null;
}

export interface Check {
  name: string;
  workflow: string | null;
  state: CheckState;
  started_at: string | null;
  completed_at: string | null;
  page: string | null;
  steps: CheckStep[];
  steps_omitted: number;
}

export interface LogLine {
  kind: "text" | "group" | "warning" | "error" | "redacted";
  text: string;
  omitted: number;
}

export interface CheckLog {
  lines: LogLine[];
  omitted_before: number;
  omitted_after: number;
}

export interface CommitCheck {
  commit: string;
  state: CheckState;
}

export interface PullNote {
  author: string | null;
  is_bot: boolean;
  written_at: string | null;
  text: string;
}

export interface CodeThread {
  path: string;
  line: number | null;
  is_resolved: boolean;
  is_outdated: boolean;
  code: DiffLine[];
  code_omitted: number;
  code_hidden: string | null;
  notes: PullNote[];
}

export interface PullEntry {
  note: PullNote;
  verdict: string | null;
  threads: CodeThread[];
}

export interface PullRequest {
  number: number;
  title: string;
  description: PullNote;
  state: "open" | "merged" | "closed";
  is_draft: boolean;
  base: string;
  head: string;
  merge_state: string;
  review: string | null;
  added: number;
  removed: number;
  changed_files: number;
  checks: Check[];
  talk: PullEntry[];
  omitted: number;
}

export interface PullRequests {
  place: string;
  branch: string;
  default_base: string | null;
  methods: MergeMethod[];
  subjects: string[];
  latest: PullRequest | null;
}

export interface NewPullRequest {
  branch: string;
  base: string;
  title: string;
  body: string;
  is_draft: boolean;
}

export interface CommitDraft {
  message: string;
  unread: string[];
}

export interface ShownImage {
  media_type: string;
  bytes: number;
  base64: string;
}

export type FileVersion = { kind: "worktree" | "staged" | "head" } | { kind: "branch"; branch: string } | { kind: "commit"; commit: string };

export interface CommitDetail {
  commit: Commit;
  message: string;
  diff: DiffReport;
}

export type GitAction =
  | { kind: "cherry_pick" | "revert"; commit: string }
  | { kind: "switch"; branch: string }
  | { kind: "merge"; branch: string; commit: string }
  | { kind: "create_branch"; name: string; from: string | null }
  | { kind: "rebase"; onto: string; commit: string }
  | { kind: "continue" | "skip" | "abort" | "fetch" | "pull" }
  | { kind: "push" | "sync"; branch: string; commit: string; to: string[] }
  | { kind: "stash"; message: string }
  | { kind: "unstash" | "drop_stash"; commit: string }
  | { kind: "restore_stash"; commit: string; message: string }
  | { kind: "delete_branch"; branch: string; commit: string; loses_commits: boolean }
  | { kind: "restore_branch"; branch: string; commit: string; upstream: string | null };

export type ActionAnswer = { state: "done" | "conflicted" } | { state: "loses_commits" | "new_commits"; commits: number } | { state: "agents_running"; agents: { id: number; name: string }[] };

export interface ChangePick {
  path: string;
  old_path: string | null;
  seen: string | null;
  lines: { removed: [number, string][]; added: [number, string][] } | null;
}

export type CompareMode = "since_start" | "against_base" | "uncommitted";

export interface LabeledDiff {
  mode: CompareMode;
  start_point_is_ancestor: boolean | null;
  fallback_reason: string | null;
  report: DiffReport;
}

export interface BranchRef {
  name: string;
  head: string;
}

export interface BranchStep {
  operation: "checkout" | "rebase";
  from_branch: string | null;
  to_branch: string | null;
  onto: string | null;
  commits_on_from: number;
}

export interface BranchTrail {
  steps: BranchStep[];
  current_branch_commits: number;
  new_branches: BranchRef[];
  changed_branches: BranchRef[];
  unrecognized_entries: number;
}

export interface BranchPoint {
  branch: string | null;
  head: string;
}

export interface ChangedFile {
  path: string;
  status: DiffFile["status"];
  changed_at: number;
  sessions: number[];
}

export interface BranchStatus {
  worktree: string;
  start: BranchPoint | null;
  current: BranchPoint | null;
  changed_files: number;
  files: ChangedFile[];
  files_omitted: number;
  secrets: string[];
  files_error: ErrorBody | null;
  trail: BranchTrail | null;
  error: ErrorBody | null;
}

export interface WorkspaceSummary {
  files: number;
  skipped: Record<string, number>;
  redacted_lines: number;
  redacted_lines_exact: boolean;
}

export interface Page {
  limit: number;
  returned: number;
  total: number;
  total_exact: boolean;
  has_more: boolean;
  next_cursor: string | null;
}

export interface Meta {
  request_id: string;
  generated_at: string;
  duration_ms: number;
  workspace?: WorkspaceSummary;
  page?: Page;
}

export interface Success<T> {
  data: T;
  meta: Meta;
  warnings: { code: string; message: string }[];
}

export interface Failure {
  recovery?: RecoveryAdvice;
  error: ErrorBody;
  meta: Pick<Meta, "request_id">;
}

export interface Rates {
  received: number;
  sent: number;
}

export interface ResourceSample {
  age_seconds: number;
  cpu: { user: number; system: number; cores: number[] } | null;
  memory: { total: number; used: number; app: number; wired: number; compressed: number; swap: { total: number; used: number } | null } | null;
  network: Rates | null;
  gpu: { load: number; memory: number } | null;
  disk: { read: number; written: number } | null;
}

export type Span = "two_minutes" | "quarter_hour" | "hour" | "day";

export interface Resources {
  interval_seconds: number;
  refresh_seconds: number;
  span_seconds: number;
  step_seconds: number;
  newest_at: number | null;
  facts: { load: [number, number, number] | null; booted_at: number | null; volume: { total: number; free: number } | null };
  samples: ResourceSample[];
  current: ResourceSample | null;
  pressure: "normal" | "warning" | "critical" | null;
  pressure_percent: number | null;
  core_groups: { kind: "efficiency" | "performance" | "super"; cores: number[] }[];
}

export type Metric = "cpu" | "memory" | "disk" | "network";

export interface ResourceDevice {
  processor_temperature: number | null;
  drive: { name: string | null; read: number | null; written: number | null; temperature: number | null; health: number | null; is_verified: boolean | null } | null;
  link: { interface: string; port: string | null; is_active: boolean | null; hardware_address: string | null; is_hardware_address_hidden: boolean; factory_address: string | null; addresses: string[]; received: number | null; sent: number | null } | null;
}

export interface Connection {
  enabled: boolean;
  target: string;
  checks: { age_seconds: number; latency_ms: number | null }[];
  latency_ms: number | null;
  jitter_ms: number | null;
  problem: string | null;
}

export interface AppUsage {
  name: string;
  processes: number;
  value: number;
  rates: Rates | null;
  members: { name: string; pid: number; value: number }[];
}

export interface AppList {
  apps: AppUsage[];
  total: number;
  unreadable: number;
  measuring: boolean;
}

export type TerminalEvent = { kind: "foreground"; process: string } | { kind: "discarded"; bytes: number } | { kind: "exited"; code: number | null; signal: string | null };

export interface UnrestoredFile {
  path: string;
  reason: string;
}

export interface RunningShell {
  path: string;
  pane: string;
}

export interface TerminalSize {
  rows: number;
  columns: number;
}

interface Channel<Message> {
  onmessage: (message: Message) => void;
}

type OutputChannel = Channel<ArrayBuffer | TerminalEvent>;

export interface ExactHit extends Hit {
  start_column: number;
  end_column: number;
  repository: string;
}

export type SearchStreamEvent =
  | { kind: "batch"; hits: ExactHit[] }
  | { kind: "complete"; answer: Success<ExactHit[]> }
  | { kind: "cancelled" };

interface Commands extends McpCommands, UsageCommands {
  current_folder: { input: undefined; output: OpenedFolder | null };
  choose_folder: { input: undefined; output: OpenedFolder | null };
  search_stream: { input: { request: { query_id: string; query: string; limit: number; cursor: string | null; options: SearchOptions }; output: Channel<SearchStreamEvent> }; output: null };
  cancel_search: { input: { query_id: string }; output: null };
  ask_stream: { input: { root: string; request: { query_id: string; question: string; worktree: string; server: string; harness: boolean; budget_tokens: number; excerpts: number }; output: Channel<AskEvent> }; output: null };
  cancel_ask: { input: { query_id: string }; output: null };
  model_state: { input: { server: string }; output: ModelState };
  read_file: { input: { path: string }; output: Success<OpenedFile> };
  list_folder: { input: { path: string }; output: Success<FolderListing> };
  list_files: { input: { worktree: string }; output: Success<FileList> };
  open_terminal: { input: TerminalSize & { path: string; pane: string; output: OutputChannel }; output: number };
  write_terminal: { input: { id: number; input: string }; output: null };
  paste_terminal: { input: { id: number; input: string }; output: boolean };
  resize_terminal: { input: TerminalSize & { id: number }; output: null };
  list_terminals: { input: undefined; output: RunningShell[] };
  acknowledge_terminal: { input: { id: number; bytes: number }; output: null };
  set_terminal_shown: { input: { id: number; shown: boolean }; output: null };
  close_terminal: { input: { id: number }; output: null };
  list_configured_agents: { input: undefined; output: AgentList };
  list_agent_hooks: { input: { versions: boolean }; output: AgentHookStatus[] };
  set_agent_hook: { input: { agent: AgentHookStatus["agent"]; installed: boolean }; output: AgentHookStatus[] };
  refresh_agent_models: { input: { name: string }; output: AgentList };
  set_agent_enabled: { input: { name: string; enabled: boolean }; output: AgentList };
  read_closed_paths: { input: undefined; output: ClosedPaths };
  close_path_to_agents: { input: { path: string }; output: ClosedPaths };
  open_path_to_agents: { input: { path: string }; output: ClosedPaths };
  save_agent_launch: { input: { change: AgentChange }; output: AgentList };
  worktree_directory: { input: undefined; output: string | null };
  choose_worktree_directory: { input: undefined; output: string | null };
  create_agent_session: { input: { worktree: string; agent: string; place: AgentPlace; run_setup?: boolean; codex_stdio?: boolean }; output: AgentSession };
  read_worktree_setup: { input: { worktree: string }; output: WorktreeSetupConfig | null };
  approve_worktree_setup: { input: { worktree: string; shown: Pick<WorktreeSetupConfig, "setup" | "archive"> }; output: WorktreeSetupConfig | null };
  save_personal_worktree_setup: { input: { worktree: string; config: Omit<WorktreeSetupConfig, "source" | "approved"> }; output: WorktreeSetupConfig | null };
  attach_agent: { input: { id: number; output: OutputChannel }; output: null };
  forget_agent_session: { input: { id: number }; output: null };
  read_session_diff: { input: { id: number; worktree: string }; output: SessionDiff };
  list_agent_sessions: { input: undefined; output: AgentSession[] };
  stop_agent_session: { input: { id: number }; output: null };
  stop_worktree_command: { input: { terminal: number }; output: null };
  remove_agent_worktree: { input: { id: number; confirmed: boolean; archive_failed_confirmed?: boolean }; output: null };
  list_handoffs: { input: { worktree: string }; output: [string, string][] };
  read_handoff: { input: { worktree: string; task: string }; output: HandoffRead };
  list_worktrees: { input: undefined; output: Success<WorktreeList> };
  folder_changes: { input: { worktree: string }; output: FolderChanges };
  read_harness_status: { input: undefined; output: HarnessStatus };
  read_interface: { input: undefined; output: Record<string, unknown> };
  save_interface: { input: { name: string; value: unknown }; output: null };
  read_diff: { input: { worktree: string; mode: CompareMode; branch: string | null }; output: Success<LabeledDiff> };
  read_changes_revision: { input: { worktree: string }; output: string };
  read_changes: { input: { worktree: string }; output: Success<LocalChanges> };
  stage_changes: { input: { worktree: string; picks: ChangePick[] }; output: null };
  unstage_changes: { input: { worktree: string; staged_revision: string; picks: ChangePick[] }; output: null };
  discard_changes: { input: { worktree: string; picks: ChangePick[] }; output: number };
  ignore_files: { input: { worktree: string; paths: string[] }; output: null };
  read_commit_agents: { input: { worktree: string; commits: string[] }; output: Success<CommitAgents[]> };
  read_conflicts: { input: { worktree: string }; output: Success<ShownConflicts> };
  read_conflict: { input: { worktree: string; path: string }; output: Success<ShownConflict> };
  resolve_conflict: { input: { worktree: string; path: string; revision: string; solution: Solution }; output: number };
  undo_discard: { input: { worktree: string; id: number }; output: UnrestoredFile[] };
  draft_commit_message: { input: { worktree: string; server: string; staged_revision: string }; output: CommitDraft };
  stop_commit_draft: { input: Record<string, never>; output: null };
  commit_changes: { input: { worktree: string; message: string; branch: string | null; staged_revision: string; picks: ChangePick[]; amend: boolean }; output: string };
  read_branches: { input: { worktree: string }; output: Success<Branches> };
  run_git_action: { input: { worktree: string; action: GitAction; branch: string | null; confirmed: boolean }; output: ActionAnswer };
  read_history: { input: { worktree: string; path: string | null; limit: number; all_branches: boolean }; output: Success<{ commits: Commit[]; has_more: boolean }> };
  read_commit: { input: { worktree: string; commit: string; ignores_whitespace: boolean }; output: Success<CommitDetail> };
  read_pull_request: { input: { worktree: string }; output: PullRequests };
  read_pull_watch: { input: undefined; output: boolean };
  set_pull_watch: { input: { enabled: boolean }; output: boolean };
  poll_pull_request: { input: { worktree: string }; output: PullRequests | null };
  read_commit_checks: { input: { worktree: string; commits: string[] }; output: CommitCheck[] };
  create_pull_request: { input: { worktree: string; wanted: NewPullRequest }; output: number };
  merge_pull_request: { input: { worktree: string; number: number; head: string; method: MergeMethod }; output: null };
  open_pull_request: { input: { worktree: string; number: number; checks: { page: string | null } | null }; output: null };
  read_check_log: { input: { worktree: string; page: string }; output: CheckLog };
  reveal_file: { input: { worktree: string; path: string }; output: null };
  read_blame: { input: { worktree: string; path: string }; output: Success<Blame> };
  read_file_diff: { input: { worktree: string; path: string; before: FileVersion | null; after: FileVersion; ignores_whitespace: boolean }; output: Success<DiffReport> };
  read_image: { input: { worktree: string; path: string; version: FileVersion }; output: Success<ShownImage | null> };
  read_version: { input: { worktree: string; path: string; version: FileVersion }; output: Success<{ lines: string[]; redacted_lines: number }> };
  watch_branches: { input: { output: Channel<BranchStatus[]> }; output: null };
  read_update_settings: { input: undefined; output: UpdateStatus };
  set_update_checks: { input: { enabled: boolean }; output: UpdateStatus };
  check_for_updates: { input: undefined; output: UpdateStatus };
  open_release: { input: undefined; output: null };
  watch_inbox: { input: { output: Channel<InboxState> }; output: null };
  mark_inbox_read: { input: { ids: number[] }; output: null };
  inbox_settings: { input: undefined; output: InboxSettings };
  save_inbox_settings: { input: { settings: InboxSettings }; output: InboxSettings };
  resources: { input: { span: Span }; output: Resources };
  resource_apps: { input: { metric: Metric }; output: AppList };
  resource_device: { input: { metric: Metric }; output: ResourceDevice };
  read_connection: { input: undefined; output: Connection };
  set_connection_checks: { input: { enabled: boolean }; output: Connection };
  hide_secrets: { input: { text: string }; output: string };
  fit_resources: { input: { height: number }; output: null };
  close_resources: { input: undefined; output: null };
  list_past_sessions: { input: { query: string; reload: boolean }; output: Success<PastSessionList> };
  read_past_session: { input: { id: string; before: number | null }; output: Success<PastSessionPage> };
  resume_past_session: { input: { id: string }; output: AgentSession };
}

declare global {
  interface Window {
    __TAURI__?: { core: { invoke: (command: string, input?: object) => Promise<unknown>; Channel: new <Message>() => Channel<Message> } };
  }
}

const OUTSIDE_DESK = "the page is not running inside FLOW Desk";

async function call<Name extends keyof Commands>(name: Name, input?: Commands[Name]["input"]): Promise<Commands[Name]["output"]> {
  if (!window.__TAURI__) throw new Error(OUTSIDE_DESK);
  return (await window.__TAURI__.core.invoke(name, input)) as Commands[Name]["output"];
}

export const readAgentUsage = () => call("read_agent_usage");
export const setUsageSource = (agent: string, enabled: boolean) => call("set_usage_source", { agent, enabled });
export const readMcpAccess = () => call("read_mcp_access");
export const readHarnessStatus = () => call("read_harness_status");
export const listMcpServers = () => call("list_mcp_servers");
export const readMcpPaste = (text: string) => call("read_mcp_paste", { text });
export const addMcpServers = (text: string, names: string[]) => call("add_mcp_servers", { text, names });
export const checkMcpServers = (names: string[]) => call("check_mcp_servers", { names });
export const changeMcpServer = (name: string, change: McpChange) => call("change_mcp_server", { name, change });
export const removeMcpServer = (name: string) => call("remove_mcp_server", { name });
export const moveAgentMcpServer = (name: string, agent: string) => call("move_agent_mcp_server", { name, agent });
export const currentFolder = () => call("current_folder");
export const chooseFolder = () => call("choose_folder");
export const searchStream = (queryId: string, query: string, limit: number, cursor: string | null, options: SearchOptions, onMessage: (message: SearchStreamEvent) => void) =>
  call("search_stream", { request: { query_id: queryId, query, limit, cursor, options }, output: channel(onMessage) });
export const cancelSearch = (queryId: string) => call("cancel_search", { query_id: queryId });
export const askStream = (root: string, queryId: string, question: string, worktree: string, server: string, harness: boolean, limits: { budget: number; excerpts: number }, onMessage: (event: AskEvent) => void) =>
  call("ask_stream", { root, request: { query_id: queryId, question, worktree, server, harness, budget_tokens: limits.budget, excerpts: limits.excerpts }, output: channel(onMessage) });
export const cancelAsk = (queryId: string) => call("cancel_ask", { query_id: queryId });
export const readModelState = (server: string) => call("model_state", { server });
export const listFolder = (path: string) => call("list_folder", { path });
export const listFiles = (worktree: string) => call("list_files", { worktree });
export const hideSecrets = (text: string) => call("hide_secrets", { text });
export const readInterface = () => call("read_interface");
export const saveInterface = (name: string, value: unknown) => call("save_interface", { name, value });
export const readFile = (path: string) => call("read_file", { path });
export const listHandoffs = (worktree: string) => call("list_handoffs", { worktree });
export const readHandoff = (worktree: string, task: string) => call("read_handoff", { worktree, task });
export const listWorktrees = () => call("list_worktrees");
export const readFolderChanges = (worktree: string) => call("folder_changes", { worktree });
export const readDiff = (worktree: string, mode: CompareMode, branch?: string) => call("read_diff", { worktree, mode, branch: branch ?? null });
export const readChangesRevision = (worktree: string) => call("read_changes_revision", { worktree });
export const readChanges = (worktree: string) => call("read_changes", { worktree });
export const stageChanges = (worktree: string, picks: ChangePick[]) => call("stage_changes", { worktree, picks });
export const unstageChanges = (worktree: string, picks: ChangePick[], stagedRevision: string) => call("unstage_changes", { worktree, picks, staged_revision: stagedRevision });
export const discardChanges = (worktree: string, picks: ChangePick[]) => call("discard_changes", { worktree, picks });
export const ignoreFiles = (worktree: string, paths: string[]) => call("ignore_files", { worktree, paths });
export const readCommitAgents = (worktree: string, commits: string[]) => call("read_commit_agents", { worktree, commits });
export const readConflicts = (worktree: string) => call("read_conflicts", { worktree });
export const readConflict = (worktree: string, path: string) => call("read_conflict", { worktree, path });
export const resolveConflict = (worktree: string, path: string, revision: string, solution: Solution) => call("resolve_conflict", { worktree, path, revision, solution });
export const undoDiscard = (worktree: string, id: number) => call("undo_discard", { worktree, id });
export const draftCommitMessage = (worktree: string, server: string, stagedRevision: string) => call("draft_commit_message", { worktree, server, staged_revision: stagedRevision });
export const stopCommitDraft = () => call("stop_commit_draft", {});
export const commitChanges = (worktree: string, message: string, branch: string | null, stagedRevision: string, picks: ChangePick[], amend: boolean) =>
  call("commit_changes", { worktree, message, branch, staged_revision: stagedRevision, picks, amend });
export const readBranches = (worktree: string) => call("read_branches", { worktree });
export const runGitAction = (worktree: string, action: GitAction, branch: string | null, confirmed: boolean) =>
  call("run_git_action", { worktree, action, branch, confirmed });
export const readHistory = (worktree: string, path: string | null, limit: number, allBranches: boolean) =>
  call("read_history", { worktree, path, limit, all_branches: allBranches });
export const readCommit = (worktree: string, commit: string, ignoresWhitespace: boolean) =>
  call("read_commit", { worktree, commit, ignores_whitespace: ignoresWhitespace });
export const readPullRequest = (worktree: string) => call("read_pull_request", { worktree });
export const readPullWatch = () => call("read_pull_watch");
export const setPullWatch = (enabled: boolean) => call("set_pull_watch", { enabled });
export const pollPullRequest = (worktree: string) => call("poll_pull_request", { worktree });
export const readCommitChecks = (worktree: string, commits: string[]) => call("read_commit_checks", { worktree, commits });
export const createPullRequest = (worktree: string, wanted: NewPullRequest) => call("create_pull_request", { worktree, wanted });
export const mergePullRequest = (worktree: string, number: number, head: string, method: MergeMethod) => call("merge_pull_request", { worktree, number, head, method });
export const readCheckLog = (worktree: string, page: string) => call("read_check_log", { worktree, page });
export const openPullRequest = (worktree: string, number: number, checks: { page: string | null } | null = null) => call("open_pull_request", { worktree, number, checks });
export const revealFile = (worktree: string, path: string) => call("reveal_file", { worktree, path });
export const readBlame = (worktree: string, path: string) => call("read_blame", { worktree, path });
export const readImage = (worktree: string, path: string, version: FileVersion) => call("read_image", { worktree, path, version });
export const readFileDiff = (worktree: string, path: string, before: FileVersion | null, after: FileVersion, ignoresWhitespace = false) =>
  call("read_file_diff", { worktree, path, before, after, ignores_whitespace: ignoresWhitespace });
export const readVersion = (worktree: string, path: string, version: FileVersion) => call("read_version", { worktree, path, version });
export const readResources = (span: Span) => call("resources", { span });
export const readResourceApps = (metric: Metric) => call("resource_apps", { metric });
export const readResourceDevice = (metric: Metric) => call("resource_device", { metric });
export const readConnection = () => call("read_connection");
export const setConnectionChecks = (enabled: boolean) => call("set_connection_checks", { enabled });
export const fitResources = (height: number) => call("fit_resources", { height });
export const closeResources = () => call("close_resources");

export const writeTerminal = (id: number, input: string) => call("write_terminal", { id, input });
export const pasteTerminal = (id: number, input: string) => call("paste_terminal", { id, input });
export const resizeTerminal = (id: number, size: TerminalSize) => call("resize_terminal", { id, ...size });
export const acknowledgeTerminal = (id: number, bytes: number) => call("acknowledge_terminal", { id, bytes });
export const setTerminalShown = (id: number, shown: boolean) => call("set_terminal_shown", { id, shown });
export const closeTerminal = (id: number) => call("close_terminal", { id });
export const listConfiguredAgents = () => call("list_configured_agents");
export const listAgentHooks = (versions: boolean) => call("list_agent_hooks", { versions });
export const setAgentHook = (agent: AgentHookStatus["agent"], installed: boolean) => call("set_agent_hook", { agent, installed });
export const refreshAgentModels = (name: string) => call("refresh_agent_models", { name });
export const setAgentEnabled = (name: string, enabled: boolean) => call("set_agent_enabled", { name, enabled });
export const readClosedPaths = () => call("read_closed_paths");
export const closePathToAgents = (path: string) => call("close_path_to_agents", { path });
export const openPathToAgents = (path: string) => call("open_path_to_agents", { path });
export const saveAgentLaunch = (change: AgentChange) => call("save_agent_launch", { change });
export const worktreeDirectory = () => call("worktree_directory");
export const chooseWorktreeDirectory = () => call("choose_worktree_directory");
export const createAgentSession = (worktree: string, agent: string, place: AgentPlace, runSetup = false, codexStdio = false) => call("create_agent_session", { worktree, agent, place, run_setup: runSetup, codex_stdio: codexStdio });
export const readWorktreeSetup = (worktree: string) => call("read_worktree_setup", { worktree });
export const approveWorktreeSetup = (worktree: string, { setup, archive }: Pick<WorktreeSetupConfig, "setup" | "archive">) => call("approve_worktree_setup", { worktree, shown: { setup, archive } });
export const savePersonalWorktreeSetup = (worktree: string, config: Omit<WorktreeSetupConfig, "source" | "approved">) => call("save_personal_worktree_setup", { worktree, config });
export const readSessionDiff = (id: number, worktree: string) => call("read_session_diff", { id, worktree });
export const listAgentSessions = () => call("list_agent_sessions");
export const stopAgentSession = (id: number) => call("stop_agent_session", { id });
export const stopWorktreeCommand = (terminal: number) => call("stop_worktree_command", { terminal });
export const removeAgentWorktree = (id: number, confirmed: boolean, archiveFailedConfirmed = false) => call("remove_agent_worktree", { id, confirmed, archive_failed_confirmed: archiveFailedConfirmed });

export const listPastSessions = (query: string, reload: boolean) => call("list_past_sessions", { query, reload });
export const readPastSession = (id: string, before: number | null) => call("read_past_session", { id, before });
export const resumePastSession = (id: string) => call("resume_past_session", { id });

export const forgetAgentSession = (id: number) => call("forget_agent_session", { id });

export const listTerminals = () => call("list_terminals");

export async function openTerminal(path: string, pane: string, size: TerminalSize, onMessage: (message: ArrayBuffer | TerminalEvent) => void): Promise<number> {
  return call("open_terminal", { path, pane, ...size, output: channel(onMessage) });
}

export async function attachAgent(id: number, onMessage: (message: ArrayBuffer | TerminalEvent) => void): Promise<void> {
  await call("attach_agent", { id, output: channel(onMessage) });
}

export async function watchBranches(onMessage: (trees: BranchStatus[]) => void): Promise<void> {
  await call("watch_branches", { output: channel(onMessage) });
}

export async function watchInbox(onMessage: (state: InboxState) => void): Promise<void> {
  await call("watch_inbox", { output: channel(onMessage) });
}

export const readUpdateSettings = () => call("read_update_settings");
export const setUpdateChecks = (enabled: boolean) => call("set_update_checks", { enabled });
export const checkForUpdates = () => call("check_for_updates");
export const openRelease = () => call("open_release");
export const markInboxRead = (ids: number[]) => call("mark_inbox_read", { ids });
export const readInboxSettings = () => call("inbox_settings");
export const saveInboxSettings = (settings: InboxSettings) => call("save_inbox_settings", { settings });

function channel<Message>(onMessage: Channel<Message>["onmessage"]): Channel<Message> {
  if (!window.__TAURI__) throw new Error(OUTSIDE_DESK);
  const output = new window.__TAURI__.core.Channel<Message>();
  output.onmessage = onMessage;
  return output;
}

export function toFailure(reason: unknown): Failure {
  if (typeof reason === "object" && reason !== null && "error" in reason && "meta" in reason) return reason as Failure;
  const message = reason instanceof Error ? reason.message : String(reason);
  return { error: { code: "internal", message, hint: null, causes: [] }, meta: { request_id: "" } };
}

export function failureReason(reason: unknown): string {
  const { message, causes } = toFailure(reason).error;
  return [message, ...causes].join(": ");
}
