import type { AgentOwnServer, McpChange, McpConnection, McpList, McpPaste, McpServer, McpState } from "../../src/mcpServers";

type Handler = (input: Record<string, unknown>) => unknown;

const AGENTS = [
  { name: "claude", provider: "Anthropic", family: "claude" as const },
  { name: "codex", provider: "OpenAI", family: "codex" as const },
];
const REPOS = ["/preview/flow", "/preview/api", "/preview/mobile-app"];
const CLAUDE_FILE = { agent: "claude", path: "~/.claude.json" };
const CODEX_FILE = { agent: "codex", path: "~/.codex/config.toml" };

const command = (text: string): McpConnection => ({ kind: "command", text, destination: { kind: "unknown" } });

const url = (address: string): McpConnection => {
  const { hostname } = new URL(address);
  const isLocal = hostname === "127.0.0.1" || hostname === "localhost";
  return { kind: "url", text: address.replace(/=[^&]*/g, "=•••"), destination: isLocal ? { kind: "local" } : { kind: "outside", hosts: [hostname] } };
};

const check = (state: McpState, reason: string | null = null) => ({ state, reason, checked_at_ms: Date.now() - 180_000 });

const server = (name: string, connection: McpConnection, change: Partial<McpServer> = {}): McpServer => ({
  name,
  connection,
  environment: [],
  headers: [],
  agents: AGENTS.map((agent) => agent.name),
  blocked_agents: [],
  repos: REPOS,
  includes_new_repos: false,
  last_check: check("ready"),
  ...change,
});

let servers: McpServer[] = [
  server("linear", url("https://mcp.linear.app/mcp"), { last_check: check("needs_sign_in", "HTTP 401"), agents: ["claude"] }),
  server("postgres", command("uvx postgres-mcp --access-mode=restricted"), { last_check: check("command_missing", "uvx: not found in PATH"), environment: ["DATABASE_URI"], repos: REPOS.slice(1, 2) }),
  server("figma", url("http://127.0.0.1:3845/mcp"), { last_check: check("unreachable", "curl: (7) Failed to connect to 127.0.0.1 port 3845"), agents: ["codex"] }),
  server("events", url("https://events.example.com/sse"), { last_check: null, agents: ["claude"], blocked_agents: [{ agent: "codex", reason: "event_stream" }] }),
  server("github", command("npx -y @modelcontextprotocol/server-github"), { environment: ["GITHUB_PERSONAL_ACCESS_TOKEN"] }),
  server("sentry", url("https://mcp.sentry.dev/mcp"), { headers: ["X-Sentry-Org"] }),
];

const own = (name: string, connection: McpConnection, change: Partial<AgentOwnServer> = {}): AgentOwnServer => ({ name, connection, environment: [], headers: [], ignored: [], is_shared: false, declared_in: [CLAUDE_FILE], ...change });

let agentOwn: AgentOwnServer[] = [
  own("context7", url("https://mcp.context7.com/mcp"), { headers: ["CONTEXT7_API_KEY"], declared_in: [CLAUDE_FILE, CODEX_FILE] }),
  own("playwright", command("npx -y @playwright/mcp@latest")),
  own("notion", url("https://mcp.notion.com/mcp"), { declared_in: [CODEX_FILE], ignored: ["startup_timeout_sec"] }),
  own("sentry", url("https://mcp.sentry.dev/mcp"), { declared_in: [CODEX_FILE], is_shared: true }),
];

const list = (): McpList => ({
  flow_mcp: {
    access: [
      { root: "/preview/flow", level: "none", worktrees: "inactive" },
      { root: "/preview/api", level: "standard", worktrees: "enabled" },
      { root: "/preview/mobile-app", level: "extended", worktrees: "confirm" },
    ],
    worktree_repos: ["/preview/api"],
  },
  servers,
  broken: [],
  agents: AGENTS,
  repos: REPOS,
  unread_repos: [],
  agent_own: agentOwn,
  agent_own_unread: [{ path: CODEX_FILE.path, name: "old-db", problem: "needs_connection", detail: null }],
  agent_own_in_projects: 2,
});

function paste(text: string): McpPaste {
  const nothing: McpPaste = { found: [], unread: [], problem: null };
  const found = (name: string, connection: McpConnection, more: Partial<McpPaste["found"][number]> = {}) => ({ name, connection, environment: [], headers: [], ignored: [], is_added: servers.some((item) => item.name === name), ...more });
  if (text.trim() === "") return nothing;
  if (!text.trim().startsWith("{")) {
    const word = text.trim().split(/\s+/)[0]!;
    if (URL.canParse(word)) return { ...nothing, found: [found(new URL(word).hostname.split(".").at(-2) ?? "server", url(word))] };
    return { ...nothing, found: [found(word, command(text.trim()))] };
  }
  try {
    const block = (JSON.parse(text) as { mcpServers?: Record<string, Record<string, unknown>> }).mcpServers ?? {};
    const result: McpPaste = { ...nothing };
    for (const [name, entry] of Object.entries(block)) {
      const more = { environment: Object.keys(entry.env ?? {}), headers: Object.keys(entry.headers ?? {}), ignored: "cwd" in entry ? ["cwd"] : [] };
      if (typeof entry.url === "string") result.found.push(found(name, url(entry.url), more));
      else if (typeof entry.command === "string") result.found.push(found(name, command([entry.command, ...((entry.args as string[] | undefined) ?? [])].join(" ")), more));
      else result.unread.push({ name, line: null, problem: "needs_connection" });
    }
    return result;
  } catch {
    return { ...nothing, problem: "not_json" };
  }
}

const toggled = (values: string[], value: string, enabled: boolean) => (enabled ? [...new Set([...values, value])] : values.filter((item) => item !== value));

const changed = (item: McpServer, change: McpChange): McpServer => {
  if (change.kind === "agent") return { ...item, agents: toggled(item.agents, change.agent, change.enabled) };
  if (change.kind === "repo") return { ...item, repos: toggled(item.repos, change.repo, change.enabled) };
  return { ...item, includes_new_repos: change.enabled };
};

export const handlers: Record<string, Handler> = {
  read_mcp_access: () => ({ access: list().flow_mcp.access, unread_repos: [] }),
  read_harness_status: () => ({ state: "ready", version: "1.7.1", rules: 12 }),
  list_mcp_servers: () => list(),
  read_mcp_paste: ({ text }) => paste(String(text)),
  add_mcp_servers: ({ text, names }) => {
    const wanted = paste(String(text)).found.filter(({ name }) => (names as string[]).includes(name));
    servers = [...servers, ...wanted.map(({ name, connection, environment, headers }) => server(name, connection, { environment, headers }))];
    return list();
  },
  check_mcp_servers: ({ names }) => {
    const wanted = names as string[];
    servers = servers.map((item) => (wanted.length === 0 || wanted.includes(item.name) ? { ...item, last_check: { ...(item.last_check ?? check("ready")), checked_at_ms: Date.now() } } : item));
    return list();
  },
  change_mcp_server: ({ name, change }) => {
    servers = servers.map((item) => (item.name === name ? changed(item, change as McpChange) : item));
    return list();
  },
  remove_mcp_server: ({ name }) => {
    servers = servers.filter((item) => item.name !== name);
    return list();
  },
  move_agent_mcp_server: ({ name }) => {
    const moved = agentOwn.find((item) => item.name === name)!;
    agentOwn = agentOwn.filter((item) => item !== moved);
    if (!moved.is_shared) servers = [...servers, server(moved.name, moved.connection, { environment: moved.environment, headers: moved.headers })];
    return { name: moved.name, backups: moved.declared_in.map(({ path }) => `${path}.flow-1766650000000.bak`), list: list() };
  },
};
