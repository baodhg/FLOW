import type { AgentFamily, AgentHookStatus, AgentList, AgentSession, BranchStatus, CheckState, ClosedPaths, ConfiguredAgent, ExactHit, FileList, LocalChanges, PullRequests, Success, WorktreeList } from "../src/core";
import { fakeAgentHooks } from "./fake/agent-hooks";
import { attachCommand, handlers as worktreeSetupHandlers, infoOf, setupConfig, startCommand, withCommands } from "./fake/worktree-setup";
import { changes as plainFolderChanges, plainFolder } from "./fake/plain-folder";
import { handlers as checkLogHandlers } from "./fake/check-log";
import { handlers as inboxHandlers } from "./fake/inbox";
import { handlers as mcpGatewayHandlers } from "./fake/mcp-gateway";
import { handlers as sessionHistoryHandlers } from "./fake/session-history";
import { askSource, handlers as askHandlers } from "./fake/ask";
import { handlers as resourceHandlers } from "./fake/resources";
import { handlers as agentUsageHandlers } from "./fake/agent-usage";

const localReport = (worktree: string, files: LocalChanges["staged"]["files"], omitted: LocalChanges["staged"]["omitted"] = []) => ({ worktree, base_branch: "", merge_base: "", files, omitted, redacted_lines: 0, truncated: false });
const oneLine = (path: string, before: string, after: string): LocalChanges["staged"]["files"][number] => ({ path, status: "modified", old_path: null, hunks: [{ header: "@@ -1 +1 @@", lines: [{ kind: "-", old_line: 1, new_line: null, text: before }, { kind: "+", old_line: null, new_line: 1, text: after }] }] });
const fakeSteps = (job: number, names: string[], last: CheckState) => ({
  page: `https://github.com/baodhg/FLOW/actions/runs/1/job/${job}`, steps_omitted: 0,
  steps: names.map((name, index) => ({ name, state: index === names.length - 1 ? last : "passed" as const, started_at: "2026-12-28T10:00:00Z", completed_at: index === names.length - 1 && last === "running" ? null : "2026-12-28T10:00:04Z" })),
});

const fakeCommits = [["d", ["c", "b"], "Merge branch 'feat/login'"], ["c", ["a"], "fix: timeout"], ["b", ["a"], "feat: retry login"], ["a", [], "chore: start"]].map(([id, parents, subject], at) => ({
  id: String(id).repeat(40), parents: (parents as string[]).map((parent) => parent.repeat(40)), author: "Preview", authored_at: 1766900000 - at * 3600, refs: at === 0 ? ["main"] : [], subject: String(subject),
}));
let watchesPulls = true;
let closedPaths: ClosedPaths = { closed: [".aws", ".kube", ".ssh"].map((path) => ({ path, is_default: true })), opened: [] };
const said = (author: string, written_at: string, text: string, is_bot = false) => ({ author, is_bot, written_at, text });
const pullRequests = (worktree: string): PullRequests => ({
  place: "github.com/baodhg/FLOW", branch: branchName(worktree), default_base: "main", methods: ["squash" as const, "rebase" as const], subjects: ["feat(login): retry three times"],
  latest: {
    number: 42, title: "feat(login): retry three times", description: said("baodhg", "2026-12-28T10:05:00Z", "Thử lại khi máy chủ bận.\n\n- [x] Giới hạn **ba lần**\n- [ ] Đo thời gian chờ"), state: "open" as const, is_draft: false, base: "main", head: "eb19188", merge_state: "unstable", review: "changes_requested", added: 12, removed: 3, changed_files: 2,
    checks: [
      { name: "check (ubuntu-latest)", workflow: "ci", state: "passed" as const, started_at: "2026-12-28T10:00:00Z", completed_at: "2026-12-28T10:01:23Z", ...fakeSteps(2, ["Set up job", "Run cargo fmt", "Run cargo test"], "passed") },
      { name: "desk", workflow: "ci", state: "running" as const, started_at: "2026-12-28T10:00:00Z", completed_at: null, ...fakeSteps(3, ["Set up job", "Run npm test"], "running") },
      { name: "lint", workflow: "ci", state: "failed" as const, started_at: "2026-12-28T10:00:00Z", completed_at: "2026-12-28T10:00:08Z", ...fakeSteps(4, ["Set up job", "Run clippy"], "failed") },
    ],
    talk: [
      { note: said("flow-ci", "2026-12-28T10:12:00Z", "Bản xem thử: [pr-42](https://example.com/pr-42)\n\n| Gói | Cỡ |\n|---|---|\n| app.js | `+1,2 KB` |", true), verdict: null, threads: [] },
      { note: said("an", "2026-12-28T10:30:00Z", ""), verdict: "commented", threads: [
        { path: "src/settings.ts", line: 8, is_resolved: true, is_outdated: true, code: [], code_omitted: 0, code_hidden: null, notes: [said("an", "2026-12-28T10:29:00Z", "Đặt tên hằng số.")] },
      ] },
      { note: said("minh", "2026-12-28T10:41:00Z", "Có cần thử lại khi mất mạng không?"), verdict: null, threads: [] },
      { note: said("an", "2026-12-28T11:00:00Z", "Chưa có giới hạn tổng thời gian."), verdict: "changes_requested", threads: [
        { path: "src/login.ts", line: 12, is_resolved: false, is_outdated: false, code_omitted: 7, code_hidden: null, code: [
          { kind: " ", old_line: 10, new_line: 10, text: "export async function login(user: User) {" },
          { kind: "-", old_line: 11, new_line: null, text: "  return retry(3);" },
          { kind: "+", old_line: null, new_line: 11, text: "  const wait = 200;" },
          { kind: "+", old_line: null, new_line: 12, text: "  return retry(5, wait);" },
        ], notes: [said("an", "2026-12-28T10:58:00Z", "Nên giới hạn tổng thời gian chờ, ví dụ `timeout: 10_000`."), said("baodhg", "2026-12-28T11:20:00Z", "Đồng ý, sẽ thêm.")] },
      ] },
      { note: said("binh", "2026-12-28T11:40:00Z", ""), verdict: "approved", threads: [] },
    ], omitted: 0,
  },
});
const localChanges = (worktree: string): LocalChanges => ({
  branch: branchName(worktree), head: "eb19188", upstream: "origin/main", ahead: 2, behind: 1, is_pushed: false, pending: null, rebasing: null, conflicts: [], staged_revision: "preview",
  staged: localReport(worktree, [oneLine("src/login.ts", "return retry(3);", "return retry(5);")]),
  unstaged: localReport(worktree, [oneLine("src/settings.ts", "timeout: 30,", "timeout: 60,")], [{ path: "Cargo.lock", reason: "lock_or_minified", status: "modified", added: 14, removed: 6 }, { path: ".env", reason: "sensitive_path", status: "untracked", added: null, removed: null }]),
  stamps: { "src/settings.ts": "1", "Cargo.lock": "1", ".env": "1" },
  secrets: [{ path: ".env", is_tracked: false }],
  is_settled: true,
});

interface Channel<Message> {
  onmessage: (message: Message) => void;
}

const ROOT = "/preview/flow";
const OPENED_AT = Date.now();
const TREES = [ROOT, "/preview/worktrees/activity-panel", "/preview/worktrees/model-probe"];
const FILES = [
  "src/login.ts",
  "src/session/token.ts",
  "AGENTS.md",
  "Cargo.toml",
  "desk/src/agents.rs",
  "desk/src/commands.rs",
  "desk/src/model_catalog.rs",
  "src/workspace.rs",
  "src/process.rs",
  "ui/src/App.tsx",
  "ui/src/core.ts",
  "ui/src/screens/Workspace.tsx",
  "ui/src/screens/ActivityList.tsx",
  "ui/src/screens/QuickOpen.tsx",
  "docs/product/design.md",
];

const success = <T>(data: T): Success<T> => ({
  data,
  meta: { request_id: crypto.randomUUID(), generated_at: new Date().toISOString(), duration_ms: 3 },
  warnings: [],
});

const agent = (name: string, family: AgentFamily | null, provider: string, enabled: boolean, models?: string[]): ConfiguredAgent => ({
  name,
  provider,
  family,
  enabled,
  program_found: enabled,
  model_catalog_source: "FLOW built-in",
  model_catalog_refreshed_at_ms: null,
  model_catalog_error: null,
  program: `/usr/local/bin/${name}`,
  default_program: `/usr/local/bin/${name}`,
  command_line: name,
  model: null,
  effort: null,
  permission: null,
  arguments: [],
  environment: [],
  choices: models ? { models, efforts: ["low", "medium", "high"] } : null,
  added: [],
  set_by_arguments: [],
  is_unrestricted: false, desk_sandbox: family === "codex" ? "--sandbox read-only" : null, dropped_arguments: [], replaced_environment: [], ignored_project_files: [],
});

let agents: AgentList = {
  agents: [
    agent("claude", "claude", "Anthropic", true, ["opus", "sonnet", "haiku"]),
    agent("codex", "codex", "OpenAI", true, ["gpt-6.3-astra", "gpt-6.2"]),
    { ...agent("opencode", "opencode", "local", true), choices: { models: ["Qwen3.5-9B-Q4_K_M.gguf"], efforts: [] }, desk_sandbox: "--standalone", ignored_project_files: ["opencode.json", "opencode.jsonc", ".opencode"] },
    { ...agent("agy", "agy", "Google", true, ["gemini-helium-high", "gemini-helium-low"]), choices: { models: ["gemini-helium-high", "gemini-helium-low"], efforts: [] }, desk_sandbox: "--no-server" },
    agent("ollama", null, "local", true),
  ],
  permission: "ask",
  path_error: null,
};

let nextSession = 8;
let sessions: AgentSession[] = [
  { id: 1, name: "claude", provider: "Anthropic", family: "claude", session_diff: true, branch: "feat/activity-panel", worktree: TREES[1]!, owns_worktree: true, state: "running", exit_code: null, running_seconds: 312, error: null, source: "hook", source_reason: null, question: null, agent_session_id: null, resumed_from: null, resumed_title: null, has_started: true, setup: null, archive: null },
  { id: 2, name: "codex", provider: "OpenAI", family: "codex", codex_stdio: true, branch: "feat/agent-model-catalog", worktree: TREES[2]!, owns_worktree: true, state: "waiting", exit_code: null, running_seconds: 95, error: null, source: "hook", source_reason: null, question: "Cho phép chạy npm test?", agent_session_id: null, resumed_from: null, resumed_title: null, has_started: true, setup: null, archive: null },
  { id: 3, name: "claude", provider: "Anthropic", family: "claude", branch: "main", worktree: ROOT, owns_worktree: false, state: "exited", exit_code: 0, running_seconds: 40, error: null, source: "guess", source_reason: "no_hook", question: null, agent_session_id: null, resumed_from: null, resumed_title: null, has_started: true, setup: null, archive: null },
  { id: 4, name: "codex", provider: "OpenAI", family: "codex", codex_stdio: true, branch: "feat/activity-panel", worktree: TREES[1]!, owns_worktree: false, state: "running", exit_code: null, running_seconds: 128, error: null, source: "guess", source_reason: "no_hook", question: null, agent_session_id: null, resumed_from: null, resumed_title: null, has_started: true, setup: null, archive: null },
  { id: 5, name: "claude", provider: "Anthropic", family: "claude", branch: "", worktree: plainFolder, owns_worktree: false, state: "running", exit_code: null, running_seconds: 56, error: null, agent_session_id: null, resumed_from: null, resumed_title: null, has_started: true, setup: null, archive: null },
  { id: 6, name: "codex", provider: "OpenAI", family: "codex", codex_stdio: true, branch: "", worktree: plainFolder, owns_worktree: false, state: "waiting", exit_code: null, running_seconds: 124, error: null, agent_session_id: null, resumed_from: null, resumed_title: null, has_started: true, setup: null, archive: null },
  { id: 7, name: "claude", provider: "Anthropic", family: "claude", branch: "feat/agent-model-catalog", worktree: TREES[2]!, owns_worktree: false, state: "done", exit_code: null, running_seconds: 610, error: null, source: "hook", source_reason: null, question: null, agent_session_id: null, resumed_from: null, resumed_title: null, has_started: true, setup: null, archive: null },
];

let hookStatuses: AgentHookStatus[] = fakeAgentHooks;

const branchName = (tree: string) => sessions.find((session) => session.worktree === tree)?.branch ?? "main";

const worktrees = (): WorktreeList => ({
  worktrees: [...TREES.map((path, index) => ({
    kind: "git" as const,
    id: index === 0 ? null : `tree-${index}`,
    path,
    repository: "flow",
    repository_root: TREES[0],
    base_branch: index === 0 ? null : "main",
    branch: branchName(path),
    changed: index * 2,
    untracked: index === 1 ? 1 : 0,
    upstream: index === 2 ? null : `origin/${branchName(path)}`,
    is_upstream_gone: index === 3,
    ahead: index === 1 ? 2 : 0,
    behind: index === 1 ? 1 : 0,
  })), { kind: "folder" as const, id: "plain-folder", path: plainFolder, repository: "plain-folder", base_branch: null, branch: null, changed: 0, untracked: 0, upstream: null, is_upstream_gone: false, ahead: 0, behind: 0 }],
  unreadable: [],
  skipped: 0,
});

const sampleFiles = [
  {path: "src/login.ts", status: "modified", before: "return retry(3);", after: "return retry(5);"},
  {path: "src/session/store.ts", status: "modified", before: "export const store = {};", after: "export const store = new Map();"},
  {path: "src/session/token.ts", status: "added", after: "export const TOKEN_TTL = 900;"},
  {path: "src/settings.ts", status: "modified", before: "timeout: 30,", after: "timeout: 60,"},
  {path: "desk/src/activity.rs", status: "added", after: "pub struct Activity;"},
  {path: "desk/src/legacy.rs", status: "deleted", before: "pub struct Legacy;"},
  {path: "ui/src/Activity.tsx", status: "modified", before: "const live = false;", after: "const live = true;"},
] as const;

const branchFiles = [
  {path: "src/login.ts", status: "modified", before: "await send();", after: "await send(user);"},
  {path: "src/retry.ts", status: "added", after: "export const RETRIES = 5;"},
] as const;

const modelFiles = [
  {path: "src/settings.ts", status: "modified", before: 'permission: "ask",', after: 'permission: "auto",'},
  {path: "desk/src/catalog.rs", status: "added", after: "pub struct Catalog;"},
  {path: "src/model.rs", status: "modified", before: "let retries = 1;", after: "let retries = 3;"},
] as const;

const statuses = (): BranchStatus[] =>
  TREES.map((worktree, index) => {
    const samples = index === 1 ? sampleFiles : index === 2 ? modelFiles : [];
    const files = samples.map(({ path, status }, i) => ({
      path,
      status,
      changed_at: OPENED_AT,
      sessions: index === 2 ? [2] : i < 3 ? [1] : i === 6 ? [1, 4] : [4],
    }));
    return {
      worktree,
      start: { branch: "main", head: "eb19188" },
      current: { branch: branchName(worktree), head: index === 0 ? "eb19188" : `b04${index}ad4` },
      changed_files: files.length,
      files,
      files_omitted: 0,
      secrets: index === 1 ? [".env"] : [],
      files_error: null,
      trail: index !== 1 ? null : {
        steps: [
          { operation: "checkout", from_branch: "main", to_branch: "feat/login-retry", onto: null, commits_on_from: 0 },
          { operation: "checkout", from_branch: "feat/login-retry", to_branch: branchName(worktree), onto: null, commits_on_from: 1 },
        ],
        current_branch_commits: 0,
        new_branches: [{ name: "feat/login-retry", head: "c0ffee1" }],
        changed_branches: [],
        unrecognized_entries: 0,
      },
      error: null,
    };
  });

const encoder = new TextEncoder();
const banner = (title: string) =>
  encoder.encode(`\x1b[1m${title}\x1b[0m\r\n\x1b[2mPreview: fake terminal, no command runs.\x1b[0m\r\n$ `).buffer;

const sourceOf = (path: string) =>
  askSource(path) ??
  (  path.endsWith(".md")
    ? ["# " + path, "", "Sample content for the preview."]
    : [`// ${path}`, "", "fn preview() {", "    let answer = 42;", "    println!(\"{answer}\");", "}"]);

const hits = (query: string): ExactHit[] =>
  FILES.filter((path) => !path.endsWith(".md"))
    .slice(0, 6)
    .map((path, index) => ({
      path: `tree-1/${path}`,
      repository: "tree-1",
      start_line: 10 + index,
      end_line: 10 + index,
      start_column: 4,
      end_column: 4 + query.length,
      score: 1,
      text: `    let value = ${query}(input);`,
    }));

const interfaceState: Record<string, unknown> = JSON.parse(localStorage.getItem("flow-preview-interface") ?? "{}");

type Handler = (input: Record<string, unknown>) => unknown;

const handlers: Record<string, Handler> = {
  current_folder: () => ({ name: "flow", path: ROOT }),
  choose_folder: () => ({ name: "flow", path: ROOT }),
  list_worktrees: () => success(worktrees()),
  list_handoffs: () => [["filters", "in_progress"]],
  read_handoff: () => ({
    target: TREES[1],
    document: {
      version: 1, task: { id: "filters", goal: "Mỗi worktree nhớ truy vấn riêng.", status: "in_progress" },
      source: { agent: "codex", project: "flow", worktree: "activity-panel", branch: "feat/activity-panel", commit: "unknown", state: "dirty" },
      decisions: ["Giữ bộ lọc trong phiên."], constraints: ["Không ghi lịch sử xuống đĩa."],
      completed: ["Đã tách bộ lọc theo đường dẫn."], in_progress: ["Quay về A vẫn thấy truy vấn của B."], pending: [],
      files: ["Filter.tsx", "Filter.test.ts"], attempts: ["Đặt lại làm mất truy vấn của A."],
      verification: [{ check: "A → B", result: "passed", reference: "worktree:activity-panel" }],
      unknowns: ["Điều gì xảy ra khi xóa B?"], omissions: [], next: "Viết test A → B → A.",
    },
  }),
  list_files: (): Success<FileList> => success({ paths: FILES, omitted: { ignored: 12 }, capped: 0 }),
  list_folder: ({ path }) => {
    const inside = String(path).startsWith("/") ? String(path).split("/").slice(3) : String(path).split("/").slice(1);
    const prefix = path === ROOT || String(path).startsWith("/preview/worktrees") || inside.length === 0 ? "" : `${inside.join("/")}/`;
    const names = new Map<string, boolean>();
    for (const file of FILES) {
      if (!file.startsWith(prefix)) continue;
      const [head, ...rest] = file.slice(prefix.length).split("/");
      if (head) names.set(head, rest.length > 0 || names.get(head) === true);
    }
    return success({ entries: [...names].map(([name, isFolder]) => ({ name, is_folder: isFolder, skipped: null })), omitted: 0 });
  },
  read_file: ({ path }) => success({ path: String(path), lines: sourceOf(String(path)), redacted_lines: 0 }),
  search_stream: ({ request, output }) => {
    const { query } = request as { query: string };
    const channel = output as Channel<unknown>;
    const found = hits(query);
    setTimeout(() => channel.onmessage({ kind: "batch", hits: found.slice(0, 3) }), 60);
    setTimeout(() => channel.onmessage({ kind: "complete", answer: { ...success(found), meta: { ...success(found).meta, page: { limit: 50, returned: found.length, total: found.length, total_exact: true, has_more: false, next_cursor: null } } } }), 160);
    return null;
  },
  cancel_search: () => null,
  open_terminal: ({ output }) => {
    setTimeout(() => (output as Channel<ArrayBuffer>).onmessage(banner("zsh")), 30);
    return 100 + Math.floor(Math.random() * 1000);
  },
  attach_agent: ({ id, output }) => {
    if (attachCommand(Number(id), output as Channel<unknown>)) return null;
    const session = sessions.find((item) => item.id === id);
    setTimeout(() => (output as Channel<ArrayBuffer>).onmessage(banner([session?.name ?? "agent", session?.branch].filter(Boolean).join(" · "))), 30);
    return null;
  },
  write_terminal: () => null,
  resize_terminal: () => null,
  acknowledge_terminal: () => null,
  set_terminal_shown: () => null,
  close_terminal: () => null,
  list_configured_agents: () => agents,
  list_agent_hooks: () => hookStatuses,
  set_agent_hook: ({ agent, installed }) => {
    hookStatuses = hookStatuses.map((item) => item.agent === agent ? { ...item, status: installed === true ? "installed" : "missing" } : item);
    return hookStatuses;
  },
  set_agent_enabled: ({ name, enabled }) => {
    agents = { ...agents, agents: agents.agents.map((item) => (item.name === name ? { ...item, enabled: Boolean(enabled) } : item)) };
    return agents;
  },
  save_agent_launch: () => agents,
  read_closed_paths: () => closedPaths,
  close_path_to_agents: ({ path }) => {
    const name = String(path).replace(/^~\//, "");
    const isDefault = closedPaths.opened.includes(name);
    return (closedPaths = { closed: [...closedPaths.closed.filter((closed) => closed.path !== name), { path: name, is_default: isDefault }], opened: closedPaths.opened.filter((opened) => opened !== name) });
  },
  open_path_to_agents: ({ path }) => {
    const found = closedPaths.closed.find((closed) => closed.path === path);
    return (closedPaths = { closed: closedPaths.closed.filter((closed) => closed !== found), opened: found?.is_default ? [...closedPaths.opened, found.path] : closedPaths.opened });
  },
  refresh_agent_models: ({ name }) => {
    agents = { ...agents, agents: agents.agents.map((entry) => {
      if (entry.name !== name || (entry.family !== "claude" && entry.family !== "codex")) return entry;
      return { ...entry, model_catalog_source: entry.family + " CLI", model_catalog_refreshed_at_ms: Date.now(),
        account: { state: "signed_in", plan: entry.family === "claude" ? "pro" : "team" },
        model_listing: entry.model ? "listed" : null };
    }) };
    return agents;
  },
  worktree_directory: () => "/preview/worktrees",
  choose_worktree_directory: () => "/preview/worktrees",
  read_session_diff: ({ id }) => ({
    files: (id === 1 ? [
      { path: "src/login.ts", status: "modified", others: [4], removed: [[8, "return retry(3);"]], added: [[8, "return retry(5);"], [9, "log.info(\"retry\");"]], problem: null },
      { path: "src/session/token.ts", status: "added", removed: [], added: [[1, "export const TOKEN_TTL = 900;"]], problem: null },
      { path: "src/session/store.ts", status: "renamed", outside: 3, removed: [], added: [[3, "export const store = new Map();"]], problem: null },
    ] : id === 4 ? [{ path: "src/login.ts", status: "modified", others: [1], removed: [], added: [[14, "audit(user);"]], problem: null }, { path: "src/settings.ts", removed: [[12, "timeout: 30,"]], added: [[12, "timeout: 60,"]], problem: null }]
      : id === 2 ? [{ path: "src/settings.ts", removed: [[24, 'permission: "ask",']], added: [[24, 'permission: "auto",']], problem: null }]       : []).map((file) => ({ outside: 0, others: [], ...file, added_total: file.added.length, removed_total: file.removed.length })),
    elsewhere: id === 1 ? [
      { branch: "feat/login-retry", deleted: false, files: [
        { path: "src/login.ts", status: "modified" as const, others: [4], outside: 0, removed: [[21, "await send();"]], added: [[21, "await send(user);"], [22, "await flush();"]], added_total: 2, removed_total: 1, problem: null },
        { path: "src/retry.ts", status: "added" as const, others: [], outside: 0, removed: [], added: [[1, "export const RETRIES = 5;"]], added_total: 1, removed_total: 0, problem: null },
      ] },
      { branch: "fix/old-session", deleted: true, files: [] },
    ] : [],
    branches_omitted: 0,
    omitted: 0,
    missed: id === 1 ? [{ path: "src/legacy.txt", reason: "Unsupported" }] : [],
    missed_total: id === 1 ? 1 : 0,
  }),
  list_agent_sessions: () => sessions.map(withCommands),
  folder_changes: () => plainFolderChanges(),
  create_agent_session: ({ worktree, agent: name, place, run_setup, codex_stdio }) => {
    const here = (place as { kind: string }).kind === "here";
    const branchOf = here ? branchName(String(worktree)) : `feat/${(place as { name: string }).name}`;
    const id = nextSession++;
    const folder = here ? (worktrees().worktrees.find((tree) => tree.id === worktree)?.path ?? ROOT) : `/preview/worktrees/${(place as { name: string }).name}`;
    if (!here) TREES.push(folder);
    const config = setupConfig();
    const change = (next: Partial<AgentSession>) => (sessions = sessions.map((item) => (item.id === id ? { ...item, ...next } : item)));
    const isAwaited = Boolean(run_setup) && config.startup === "wait";
    const setup = run_setup
      ? startCommand(folder, config.setup ?? ":", (run) => {
          if (!isAwaited) return;
          if (run.state === "done") change({ state: "running", has_started: true });
          else if (run.state === "stopped") change({ state: "stopped" });
          else change({ state: "failed", error: `worktree setup ended with exit code ${run.code}` });
        })
      : undefined;
    const session: AgentSession = {
      codex_stdio: Boolean(codex_stdio),
      id,
      name: String(name),
      provider: agents.agents.find((item) => item.name === name)?.provider ?? "local",
      family: agents.agents.find((item) => item.name === name)?.family ?? null,
      branch: branchOf,
      worktree: folder,
      owns_worktree: !here,
      state: isAwaited ? "setup" : "running",
      exit_code: null,
      running_seconds: 0,
      error: null,
      source: "guess",
      source_reason: "no_hook",
      question: null,
      has_started: !isAwaited,
      setup: setup === undefined ? null : infoOf(setup),
      archive: null,
      agent_session_id: null,
      resumed_from: null,
      resumed_title: null,
    };
    sessions = [...sessions, session];
    return session;
  },
  stop_agent_session: ({ id }) => {
    const waiting = sessions.find((session) => session.id === id && session.state === "setup")?.setup;
    if (waiting) return worktreeSetupHandlers.stop_worktree_command!({ terminal: waiting.terminal });
    sessions = sessions.map((session) => (session.id === id ? { ...session, state: "stopped" } : session));
    return null;
  },
  forget_agent_session: ({ id }) => {
    sessions = sessions.filter((session) => session.id !== id);
    return null;
  },
  remove_agent_worktree: async ({ id, archive_failed_confirmed }) => {
    const { archive } = setupConfig();
    const session = sessions.find((item) => item.id === id);
    if (archive && session?.setup && !archive_failed_confirmed) {
      const state = await new Promise((resolve) => {
        const terminal = startCommand(session.worktree, archive, (run) => resolve(run.state));
        sessions = sessions.map((item) => (item.id === id ? { ...item, archive: infoOf(terminal) } : item));
      });
      if (state !== "done") throw { error: { code: "invalid_argument", message: `worktree archive failed: it ${state === "stopped" ? "was stopped" : "ended with exit code 7"}; confirm removal to continue`, hint: null, causes: [] }, meta: { request_id: "" } };
    }
    sessions = sessions.filter((item) => item.id !== id);
    const removed = TREES.indexOf(session?.worktree ?? "");
    if (removed > 0) TREES.splice(removed, 1);
    return null;
  },
  read_diff: ({ worktree, mode, branch }) =>
    success({
      mode,
      start_point_is_ancestor: true,
      fallback_reason: null,
      report: {
        worktree: String(worktree),
        base_branch: "main",
        merge_base: "eb19188",
        files: (branch ? branchFiles : worktree === "tree-1" ? sampleFiles : modelFiles).map((file) => ({
          path: file.path, status: file.status, old_path: null,
          hunks: [{header: file.status === "added" ? "@@ -0,0 +1 @@" : file.status === "deleted" ? "@@ -1 +0,0 @@" : "@@ -1 +1 @@", lines: [
            ...("before" in file ? [{kind: "-",old_line:1,new_line:null,text:file.before}] : []),
            ...("after" in file ? [{kind: "+",old_line:null,new_line:1,text:file.after}] : []),
          ]}],
        })),
        omitted: branch || worktree !== "tree-1" ? [] : [{ path: "Cargo.lock", reason: "lock_or_minified", status: "modified", added: 14, removed: 6 }, { path: ".env", reason: "sensitive_path", status: "untracked", added: null, removed: null }],
        redacted_lines: 0,
        truncated: false,
      },
    }),
  read_changes_revision: () => "preview",
  read_changes: ({ worktree }) => success(localChanges(String(worktree))),
  stage_changes: () => null,
  unstage_changes: () => null,
  discard_changes: () => 1,
  ignore_files: () => null,
  undo_discard: () => null,
  read_commit_agents: () => success([{ commit: "eb19188", agents: [1], is_read: true }, { commit: "a41c7d2", agents: [1, 2], is_read: true }]),
  read_conflicts: () => success({ operation: null, current: { branch: "main", commit: null }, incoming: { branch: null, commit: null }, files: [], agents: {} }),
  read_conflict: ({ path }) => success({ path: String(path), revision: "1", hunks: [], change: null, skipped: null, agents: [] }),
  resolve_conflict: () => 1,
  draft_commit_message: () => ({ message: "feat(login): thử lại khi máy chủ bận", unread: ["Cargo.lock"] }),
  stop_commit_draft: () => null,
  commit_changes: () => "eb19188",
  read_branches: ({ worktree }) => success({
    local: [branchName(String(worktree)), "main", "fix/login"].filter((name, at, all) => all.indexOf(name) === at).map((name) => ({ name, commit: "eb19188", upstream: null, worktree: null, committed_at: 1766900000 })),
    remote: ["origin/main", "origin/feat/remote-only"].map((name) => ({ name, commit: "a41c7d2" })),
    stashes: [{ commit: "eb19188", message: "On main: wip: retry backoff", created_at: 1766900000 }],
    push_target: { remote: "origin", addresses: ["https://github.com/baodhg/FLOW.git"], fetch_address: "https://github.com/baodhg/FLOW.git" },
    outgoing: { branch: branchName(String(worktree)), commit: "eb19188", commits: [{ id: "eb19188", subject: "feat(login): retry when the server is busy" }, { id: "a41c7d2", subject: "test(login): cover the retry limit" }, { id: "77f0b31", subject: "chore: bump the client" }], omitted: 0 },
  }),
  read_history: () => success({ commits: fakeCommits, has_more: false }),
  read_commit: ({ worktree, commit }) => {
    const found = fakeCommits.find(({ id }) => id === commit) ?? fakeCommits[0]!;
    return success({ commit: found, message: found.subject, diff: localReport(String(worktree), [oneLine("src/login.ts", "return retry(3);", "return retry(5);")], [{ path: "Cargo.lock", reason: "lock_or_minified", status: "modified", added: 1, removed: 1 }, { path: ".github/workflows/ci.yml", reason: "hidden", status: "modified", added: 1, removed: 1 }, { path: ".env", reason: "sensitive_path", status: "added", added: 1, removed: null }]) });
  },
  read_pull_request: ({ worktree }) => pullRequests(String(worktree)),
  read_pull_watch: () => watchesPulls,
  set_pull_watch: ({ enabled }) => (watchesPulls = Boolean(enabled)),
  poll_pull_request: ({ worktree }) => (watchesPulls ? pullRequests(String(worktree)) : null),
  read_commit_checks: ({ commits }) => (watchesPulls ? (commits as string[]).map((commit, index) => ({ commit, state: (["running", "passed", "failed", "passed"] as const)[index % 4]! })) : []),
  create_pull_request: () => 43,
  merge_pull_request: () => null,
  open_pull_request: () => null,
  reveal_file: () => null,
  read_blame: ({ path }) => success({ commits: fakeCommits.slice(0, 2).map(({ id, author, authored_at, subject }) => ({ id, author, authored_at, subject })), lines: sourceOf(String(path)).map((_, index) => (index % 9 === 4 ? null : index % 9 < 4 ? 0 : 1)) }),
  read_image: () => success(null),
  read_file_diff: ({ worktree, path }) => success(localReport(String(worktree), [oneLine(String(path), 'version = "1.0.1"', 'version = "1.0.2"')])),
  read_version: ({ path }) => success({ lines: sourceOf(String(path)), redacted_lines: 0 }),
  run_git_action: () => ({ state: "done" as const }),
  watch_branches: ({ output }) => {
    const channel = output as Channel<BranchStatus[]>;
    channel.onmessage(statuses());
    setInterval(() => channel.onmessage(statuses()), 5000);
    return null;
  },
  read_interface: () => interfaceState,
  hide_secrets: ({ text }) => text,
  save_interface: ({ name, value }) => {
    interfaceState[String(name)] = value;
    localStorage.setItem("flow-preview-interface", JSON.stringify(interfaceState));
    return null;
  },
  ...resourceHandlers,
  ...worktreeSetupHandlers,
  ...inboxHandlers,
  ...mcpGatewayHandlers,
  ...sessionHistoryHandlers,
  ...checkLogHandlers,
  ...agentUsageHandlers,
  ...askHandlers,
};

class FakeChannel<Message> implements Channel<Message> {
  onmessage: (message: Message) => void = () => {};
}

export function installFakeDesk(): void {
  window.__TAURI__ = {
    core: {
      Channel: FakeChannel as unknown as new <Message>() => Channel<Message>,
      invoke: async (command, input) => {
        const handler = handlers[command];
        if (!handler) throw { error: { code: "preview", message: `preview has no fake for ${command}`, hint: null, causes: [] }, meta: { request_id: "" } };
        await new Promise((resolve) => setTimeout(resolve, 20));
        return handler((input ?? {}) as Record<string, unknown>);
      },
    },
  };
}
