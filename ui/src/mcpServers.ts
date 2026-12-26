import type { AgentFamily } from "./core";
import type { StatusIconState } from "./kit";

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
}

export const flowLevels = { none: "Chưa cấp", local: "Local Only", standard: "Tiêu chuẩn", extended: "Mở rộng", unreadable: "Không đọc được" };
export const flowScopes = { inactive: "Không áp dụng", confirm: "Cần xác nhận lại", enabled: "Áp dụng", unknown: "Chưa xác định" };

export function flowCommand({ root, level, worktrees, harness }: FlowAccess) {
  if (worktrees === "enabled" || worktrees === "unknown" || level === "unreadable") return null;
  if (/[\x00-\x1f\x7f-\x9f\u2028\u2029\u202a-\u202e\u2066-\u2069]/u.test(root + (harness ?? ""))) return null;
  const quote = (path: string) => "'" + path.replaceAll("'", "'\\''") + "'";
  const grant = level === "extended" ? "extended" : "standard";
  const program = harness ? " --harness " + quote(harness) : "";
  return "flow-local mcp-access " + grant + " --repo " + quote(root) + " --desk-worktrees" + program;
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
  list_mcp_servers: { input: undefined; output: McpList };
  read_mcp_paste: { input: { text: string }; output: McpPaste };
  add_mcp_servers: { input: { text: string; names: string[] }; output: McpList };
  check_mcp_servers: { input: { names: string[] }; output: McpList };
  change_mcp_server: { input: { name: string; change: McpChange }; output: McpList };
  remove_mcp_server: { input: { name: string }; output: McpList };
  move_agent_mcp_server: { input: { name: string; agent: string }; output: McpMove };
}

const STATE_LABELS: Record<McpState, string> = {
  ready: "Chạy được",
  needs_sign_in: "Cần đăng nhập",
  command_missing: "Không tìm thấy lệnh",
  unreachable: "Không kết nối được",
  failed: "Không chạy được",
};

const PROBLEMS: Record<McpProblem, string> = {
  not_json: "JSON chưa đúng cú pháp",
  not_a_block: "Cần khối JSON mcpServers",
  empty_block: "Khối này không có server nào",
  not_an_object: "Cần một object",
  needs_connection: "Cần command hoặc url",
  invalid_url: "URL cần bắt đầu bằng http:// hoặc https://",
  arguments_not_text: "args cần là danh sách chuỗi",
  environment_not_text: "env cần giá trị dạng chuỗi",
  headers_not_text: "headers cần giá trị dạng chuỗi",
  invalid_variable_name: "Tên biến môi trường không hợp lệ",
  invalid_header_name: "Tên header không hợp lệ",
  control_character: "Có ký tự điều khiển",
  unknown_transport: "Kiểu kết nối chưa hỗ trợ",
  unclosed_quote: "Dấu nháy chưa đóng",
  trailing_backslash: "Dấu \\ ở cuối chưa có ký tự theo sau",
  curly_quote: "Dấu nháy cong không phải dấu nháy của lệnh",
  long_dash: "Dấu gạch dài không phải dấu - của lệnh",
  missing_command: "Chưa có lệnh sau biến môi trường",
  agent_command: "Chỉ dán lệnh chạy server, bỏ phần mcp add",
  unreadable: "Không đọc được tệp",
};

const BLOCK_REASONS: Record<McpBlockReason, string> = {
  no_server_flag: "FLOW chưa biết cách truyền server cho agent này",
  event_stream: "Agent này không nhận server kiểu SSE",
};

export const problemText = (problem: McpProblem): string => PROBLEMS[problem];
export const blockText = (reason: McpBlockReason): string => BLOCK_REASONS[reason];

export function stateIcon(check: McpCheck | null): StatusIconState | "attention" | null {
  if (!check) return "idle";
  if (check.state === "ready") return null;
  return check.state === "needs_sign_in" ? "attention" : "failed";
}

export function stateText(check: McpCheck | null, age: (at: number) => string): string {
  if (!check) return "Chưa kiểm";
  return [STATE_LABELS[check.state], check.reason, `Lần kiểm: ${age(check.checked_at_ms)}`].filter(Boolean).join("\n");
}

export function destinationText(destination: McpDestination): string {
  if (destination.kind === "outside") return `Gửi dữ liệu tới ${destination.hosts.join(", ")}`;
  return destination.kind === "local" ? "Trên máy này" : "Chưa rõ nơi gửi";
}
