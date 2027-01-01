import type { AgentFamily } from "./core";
import type { StatusIconState } from "./kit";
import { labels, t } from "./language.ts";

export type McpState = "ready" | "needs_sign_in" | "command_missing" | "unreachable" | "failed";
export type McpDestination = { kind: "local" } | { kind: "outside"; hosts: string[] } | { kind: "unknown" };
export type McpProblem =
  | "not_json"
  | "not_a_block"
  | "empty_block"
  | "not_an_object"
  | "needs_connection"
  | "invalid_url"
  | "arguments_not_text"
  | "environment_not_text"
  | "headers_not_text"
  | "invalid_variable_name"
  | "invalid_header_name"
  | "control_character"
  | "unknown_transport"
  | "unclosed_quote"
  | "trailing_backslash"
  | "curly_quote"
  | "long_dash"
  | "missing_command"
  | "agent_command"
  | "unreadable";
export type McpBlockReason = "no_server_flag" | "event_stream";

export interface McpConnection {
  kind: "command" | "url";
  text: string;
  destination: McpDestination;
}

export interface McpCheck {
  state: McpState;
  reason: string | null;
  checked_at_ms: number;
}

export interface McpServer {
  name: string;
  connection: McpConnection;
  environment: string[];
  headers: string[];
  agents: string[];
  blocked_agents: { agent: string; reason: McpBlockReason }[];
  repos: string[];
  includes_new_repos: boolean;
  last_check: McpCheck | null;
}

export interface AgentOwnServer {
  name: string;
  connection: McpConnection;
  environment: string[];
  headers: string[];
  ignored: string[];
  is_shared: boolean;
  declared_in: { agent: string; path: string }[];
}

export interface FlowAccess {
  root: string;
  level: "none" | "local" | "standard" | "extended" | "unreadable";
  worktrees: "inactive" | "confirm" | "enabled" | "unknown";
  harness?: string;
  problem?: string;
}

export const flowLevels = { get none() { return t("notGranted"); }, local: "Local Only", get standard() { return t("standard"); }, get extended() { return t("extended"); }, get unreadable() { return t("unreadable"); } };
export const flowScopes = labels({ inactive: "notApplicable", confirm: "needsConfirmationAgain", enabled: "applied", unknown: "unknownHandoffPanel" });

export function flowCommand({ root, level, worktrees, harness }: FlowAccess) {
  if (worktrees === "enabled" || worktrees === "unknown" || level === "unreadable") return null;
  if (/[\x00-\x1f\x7f-\x9f\u2028\u2029\u202a-\u202e\u2066-\u2069]/u.test(root + (harness ?? ""))) return null;
  const quote = (path: string) => "'" + path.replaceAll("'", "'\\''") + "'";
  const grant = level === "extended" ? "extended" : "standard";
  const program = harness ? " --harness " + quote(harness) : "";
  return "flow-local mcp-access " + grant + " --repo " + quote(root) + " --desk-worktrees" + program;
}

export interface McpAccess {
  access: FlowAccess[];
  unread_repos: { path: string; reason: string }[];
}

export interface McpList {
  flow_mcp: { access: FlowAccess[]; worktree_repos: string[] };
  servers: McpServer[];
  broken: { name: string | null; reason: string }[];
  agents: { name: string; provider: string; family: AgentFamily | null }[];
  repos: string[];
  unread_repos: { path: string; reason: string }[];
  agent_own: AgentOwnServer[];
  agent_own_unread: { path: string; name: string | null; problem: McpProblem; detail: string | null }[];
  agent_own_in_projects: number;
}

export interface McpPaste {
  found: { name: string; connection: McpConnection; environment: string[]; headers: string[]; ignored: string[]; is_added: boolean }[];
  unread: { name: string | null; line: number | null; problem: McpProblem }[];
  problem: McpProblem | null;
}

export interface McpMove {
  name: string;
  backups: string[];
  list: McpList;
}

export type McpChange = { kind: "agent"; agent: string; enabled: boolean } | { kind: "repo"; repo: string; enabled: boolean } | { kind: "new_repos"; enabled: boolean };

export interface McpCommands {
  read_mcp_access: { input: undefined; output: McpAccess };
  list_mcp_servers: { input: undefined; output: McpList };
  read_mcp_paste: { input: { text: string }; output: McpPaste };
  add_mcp_servers: { input: { text: string; names: string[] }; output: McpList };
  check_mcp_servers: { input: { names: string[] }; output: McpList };
  change_mcp_server: { input: { name: string; change: McpChange }; output: McpList };
  remove_mcp_server: { input: { name: string }; output: McpList };
  move_agent_mcp_server: { input: { name: string; agent: string }; output: McpMove };
}

const STATE_LABELS: Record<McpState, string> = labels({
  ready: "working",
  needs_sign_in: "signInRequired",
  command_missing: "commandNotFound",
  unreachable: "cannotConnect",
  failed: "cannotRun",
});

const PROBLEMS: Record<McpProblem, string> = labels({
  not_json: "invalidJsonSyntax",
  not_a_block: "anMcpserversJsonBlockIsRequired",
  empty_block: "thisBlockHasNoServers",
  not_an_object: "mustBeAnObject",
  needs_connection: "needsCommandOrUrl",
  invalid_url: "urlMustStartWithHttpOr",
  arguments_not_text: "argsMustBeAListOf",
  environment_not_text: "envValuesMustBeStrings",
  headers_not_text: "headersValuesMustBeStrings",
  invalid_variable_name: "invalidEnvironmentVariableName",
  invalid_header_name: "invalidHeaderName",
  control_character: "containsControlCharacters",
  unknown_transport: "unsupportedConnectionType",
  unclosed_quote: "unclosedQuote",
  trailing_backslash: "trailingHasNoCharacterAfterIt",
  curly_quote: "curlyQuotesAreNotShellQuotes",
  long_dash: "aLongDashIsNotA",
  missing_command: "noCommandAfterTheEnvironmentVariables",
  agent_command: "pasteOnlyTheCommandThatRuns",
  unreadable: "cannotReadTheFile",
});

const BLOCK_REASONS: Record<McpBlockReason, string> = labels({
  no_server_flag: "flowDoesNotKnowHowTo",
  event_stream: "thisAgentDoesNotAcceptSse",
});

export const problemText = (problem: McpProblem): string => PROBLEMS[problem];
export const blockText = (reason: McpBlockReason): string => BLOCK_REASONS[reason];

export function stateIcon(check: McpCheck | null): StatusIconState | "attention" | null {
  if (!check) return "idle";
  if (check.state === "ready") return null;
  return check.state === "needs_sign_in" ? "attention" : "failed";
}

export function stateText(check: McpCheck | null, age: (at: number) => string): string {
  if (!check) return t("notChecked");
  return [STATE_LABELS[check.state], check.reason, t("lastCheckAge", { age: age(check.checked_at_ms) })].filter(Boolean).join("\n");
}

export function destinationText(destination: McpDestination): string {
  if (destination.kind === "outside") return t("sendsDataToHosts", { hosts: destination.hosts.join(", ") });
  return destination.kind === "local" ? t("onThisMachine") : t("destinationUnknown");
}
