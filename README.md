*English · [Tiếng Việt](README.vi.md)*

# FLOW

**One workspace. Any agent. Stay in FLOW.**

Agents are interchangeable. Your project context isn't.

FLOW is a local-first, agent-agnostic workspace where any coding agent, cloud or local AI, works in its own Git worktree, shares one project context over MCP, and hands off tasks without losing the thread.

[![CI](https://github.com/baodhg/FLOW/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/baodhg/FLOW/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-3f5cff)](#license)

> Early stage (0.2). Releases are source only until Desk can be signed and notarized, so you build from source. The desktop app targets macOS and its interface is in English by default, with Vietnamese available in Settings.

## Product preview

![Several agents running in separate worktrees, with the diff of one branch open](assets/desk-review.png)

*UI preview with sample data: agents grouped by worktree, and the diff of one branch.*

![Settings page listing MCP servers shared between agents](assets/desk-mcp.png)

*UI preview with sample data: MCP servers configured once and shared with each agent.*

## Why FLOW?

- **Project context should outlive the agent.** Code search, project rules and handoffs live on your machine, outside any one agent. Change the agent or the model and they stay.
- **Agents get in each other's way.** FLOW gives each agent its own Git worktree by default, so your working tree stays as you left it.
- **Several agents are hard to follow.** One window shows which agent is running, waiting for you, finished or failed, and which files changed.
- **Cloud and local AI both belong here.** Run a cloud agent when you choose to, or ask a model that runs entirely on your machine.

## Key features

### Desk, the desktop app

Desk is usable today and still in progress. This is what works now:

| Feature | What you can do |
|---|---|
| Worktrees | Open several repositories and worktrees in one window, and run setup commands when a worktree is created |
| Agents | Run several agents side by side, see their status, stop each one, and see which branch and files they touched |
| Terminal | Open your own shell in any worktree, in tabs and split panes |
| Diff review | Read the diff by file and line, write comments on lines and send them to that worktree's agent. Comments are lost when Desk closes |
| Inbox | See which agents are waiting, finished or failed, and jump to the right tab |
| Session history | Read past sessions stored on your machine by agents with history support, and resume them |
| Shared MCP servers | Add a server once and enable it per agent and per repository. OAuth is not supported yet |
| Token usage | See token counts from the local logs of supported agents, after you turn each source on |
| Update check | Get a notice when a new version is out. FLOW never downloads or installs it for you |

### Local AI

`flow-local ask` answers questions about your code with a model that runs on your own machine. FLOW sends your question and code only to a loopback address, never to a cloud service.

- The model searches and reads your repository step by step, then answers with `file:line` citations.
- FLOW checks every citation against the source text and reports the parts it could not answer.
- In the recorded run, 51 of 60 answers were correct and 116 of 116 citations matched the source. That run used build `7ec47e2` with Qwen3.6 35B-A3B UD-IQ4_XS and default settings on one Apple M6 with 32 GB, on 2026-12-26. See [Benchmarks](#benchmarks).
- You choose the model, and `bench` measures how it performs on your machine.

Run `flow-local ask` in a terminal or open **Hỏi mã** in Desk. In Desk, select a citation to open the source in the worktree you asked about. Ask is read-only and is not exposed through MCP.

### Shared project context

- Search code by keyword, identifier, question or exact match.
- Assemble project rules and relevant code within a token budget.
- Serve read-only tools to MCP clients over stdio, with access you grant per repository.
- Save, review and export task handoffs. Continuing a task automatically is not available yet.

These run in `flow-local`, which does not edit your code. Agents you run in Desk can, within the permissions you give them.

## Agent adapters available today

"Any agent" is the direction, and this list is growing. An adapter tells FLOW how to work with one command-line agent. To add one, follow the [adapter guide](CONTRIBUTING.md#add-an-agent-adapter).

| | Claude Code | Codex | opencode | Antigravity CLI (agy) | Agents without an adapter |
|---|---|---|---|---|---|
| Code is sent to | Anthropic | OpenAI | Nowhere, the model runs on this machine | Google | The provider you declare |
| Run in a worktree, with terminal and diff | Yes | Yes | Yes | Yes | Yes, once you declare the program |
| Status from hooks | Yes | Yes | No, status is estimated from output | No, status is estimated from output | No, status is estimated from output |
| Model, effort and permission choices | Yes | Yes | Model and permission | Model and permission | No, pass your own arguments |
| Shared MCP servers from Desk | Yes | Yes, except SSE servers | Yes, except SSE servers | No | No |
| Session history and resume | Yes | Yes | No | No | No |
| Logo | Yes | Yes | Local model icon | Yes | Neutral icon |

You can run an agent that has no adapter. There is no form for this yet, so declare it in `~/Library/Application Support/FLOW/settings.json`, keeping any settings already in the file, then restart Desk:

```json
{
  "agents": [
    {
      "name": "my-agent",
      "program": "my-agent",
      "arguments": [],
      "provider": "Name of the provider that receives your code, or local",
      "enabled": true
    }
  ]
}
```

FLOW shows the provider you write here and cannot verify it. Agent logos belong to their owners and do not imply endorsement.

## Quick start

You need Git and Rust 1.100 or later. FLOW is developed on macOS and the command line is also tested on Ubuntu.

| Platform | Desk | Command line |
|---|---|---|
| macOS on Apple silicon | Supported, tested on macOS 27.3 | Supported |
| Ubuntu | Untested | Supported, tested by CI |
| Intel Mac, Windows | Untested | Untested |

```sh
git clone https://github.com/baodhg/FLOW.git
cd FLOW
```

### Open Desk

Desk needs macOS and Node.js 24 or later. Install and sign in to your agents separately.

```sh
cd ui && npm ci && npm run build && cd ..
cargo run --locked -p flow-desk -- ~/my-project
```

To build the app bundle, install the Tauri CLI first:

```sh
cargo install tauri-cli --version 2.13.0 --locked
cd desk && cargo tauri build -- --locked
```

The bundle is written to `target/release/bundle/macos/FLOW.app`. It is not signed with a Developer ID, so use it on the Mac that built it. It declares macOS 11.0, the lowest version the binary accepts, but has only been tried on macOS 27.3.

To update or go back, check out the version you want and build again. Running agents and terminals carry over between builds that have the session host. Version 0.2.0 does not have it, so finish your sessions before you move from or to 0.2.0.

### Use the command line

No model is needed to build, search or assemble context.

```sh
cargo build --release --locked
./target/release/flow-local doctor
./target/release/flow-local search "refresh token" --repo ~/my-project
./target/release/flow-local context "fix session renewal" --repo ~/my-project
```

| Command | What it does |
|---|---|
| `ask` | Answers a question about the code with checked `file:line` citations; needs a running `llama-server` |
| `doctor` | Shows hardware, model runtimes, FLOW Harness and the number of readable files |
| `search` | Finds code by keyword, identifier or question and returns `file:line` |
| `find` | Finds every exact match in a folder, with case, whole-word and regular expression options |
| `context` | Combines project rules and relevant code within a token budget |
| `bench` | Measures a running `llama-server` with a prompt taken from real code |
| `repos <dir>` | Lists repositories and worktrees to a limited depth, with their Git status |
| `diff <worktree>` | Shows the diff against the base branch and hides lines that look like secrets |
| `handoff` | Checks, saves, lists, shows, exports and deletes task handoffs |
| `mcp-access` | Grants or revokes MCP access for one repository |
| `mcp` | Serves read-only tools over stdio for one approved repository |

Commands with a `--json` option follow [one output contract](docs/architecture/output-contract.md) for data, errors and paging. Add `-v` to see logs.

### Ask about your code

```sh
llama-server -m <model.gguf> --host 127.0.0.1 --ctx-size 34000 --port 8080 --parallel 1 --reasoning-budget 256 --reasoning-format deepseek --cache-ram 0
./target/release/flow-local ask "when does a login session expire?" --repo ~/my-project
```

On a machine with 32 GB or more, use Qwen3.6 35B-A3B UD-IQ4_XS (17.7 GB). With less memory, Qwen3.5 9B Q4_K_M (5.68 GB) works but is less accurate.

Other models need tool calling and reasoning. The server must support `reasoning_budget_tokens`, return `reasoning_content` separately, and provide `/props`, `/apply-template` and `/tokenize`. `--cache-ram 0` helps large models avoid extra swap. In a test with the 35B model, swap grew from 2.2 to 9.8 GB with that cache on.

The model can search by keyword or exact string, list declarations and read up to 120 lines at a time from the scanned files. After at most 16 steps it must answer from the evidence it has seen or say that evidence is missing. Each reading or answering turn has at most 256 reasoning tokens.

`ask` defaults to `--budget 32000 --limit 8`. The budget includes room for the answer, and the limit is the number of excerpts per keyword search. Start the server with `--ctx-size 34000` to use the full budget. If the server's context is smaller, FLOW uses that size and warns you with both numbers. Reading more can take longer. `context` still defaults to 8,000 tokens.

FLOW checks each claim, and reports unanswered parts, skipped results and shortened lines. A citation can point to a real line and still be about something else, so read the cited lines before relying on an answer.

### Benchmark a model

```sh
llama-server -m <model.gguf> --ctx-size 34000 --port 8080
./target/release/flow-local bench --repo ~/my-project --prompt-tokens 32768
```

### Share code and rules over MCP

Each client starts one process for one repository. Only grant access to clients you trust. A client that uses a cloud model can forward what it receives, and secret filtering can miss data.

1. Run this in your own terminal with the path to your repository. Check the repository and access level, then type `yes`.

   ```sh
   ./target/release/flow-local mcp-access local --repo ~/my-project
   ```

   If the repository has FLOW Harness rules, add `--harness /absolute/path/to/flow` when you grant access. Use only a program you have checked, stored outside the repository. If a required rule source is missing, `flow_context` refuses to return data.

2. Configure a stdio server in your client, using absolute paths for both values. For `local` access, set `FLOW_MCP_LOCAL_KEY` to the key shown in your terminal, in this server's environment only. Do not put the key in the repository or a shared shell profile.

   ```json
   {
     "mcpServers": {
       "flow": {
         "command": "/absolute/path/to/flow-local",
         "args": ["mcp", "--repo", "/absolute/path/to/my-project"]
       }
     }
   }
   ```

3. Call `flow_status` to check the connection. Try `flow_search` with `{"query":"refresh token","limit":2}`, then `flow_context` with `{"task":"renew session"}`. For the next page, pass `meta.page.next_cursor` as `cursor` with the same query.

4. To stop sharing with every client of the repository, run this and confirm:

   ```sh
   ./target/release/flow-local mcp-access revoke --repo ~/my-project
   ```

To attach FLOW MCP to each Desk session’s worktree, run this command in a terminal and confirm with `yes`. Enable it only if you agree to let the agent forward uncommitted code and project rules to its provider.

```sh
./target/release/flow-local mcp-access standard --repo ~/my-project --desk-worktrees
```

Use the main repository path. Access covers sessions started or resumed there and in valid linked worktrees under the folder you selected in Desk, including manually created worktrees. Existing grants stay unchanged until you confirm again. To stop sharing with worktrees, grant access again without `--desk-worktrees` or revoke access.

If you haven’t selected a worktree folder or the worktree is outside it, FLOW MCP returns an error explaining why. The agent and servers you added still work. See [access scope](docs/decisions/ADR-0020-mcp-follows-session-worktree.md).

Use `local` only for clients that process everything on your machine. If you accept forwarding to the cloud, use `standard` to share code and rules, or `extended` to add memory and plans. Both levels apply to every client that can start FLOW under your account for that repository. Restart the server in your client after changing access. Revoking blocks the next response but cannot remove copies already received. See the [access limits](docs/architecture/security.md) and [tool contract](docs/architecture/output-contract.md).

### Hand off unfinished work

A handoff is a JSON v1 file with the summary, decisions, unfinished work, test results and next step that you choose to keep. Use the same stable project folder for `--repo` when you switch agents.

If your version of FLOW Harness supports handoffs, call `$flow-handoff checkpoint` in chat to write a real one, or try made-up data:

```sh
flow handoff example | ./target/release/flow-local handoff check
flow handoff example | ./target/release/flow-local handoff save --repo ~/my-project
./target/release/flow-local handoff list --repo ~/my-project
./target/release/flow-local handoff show renew-loan --repo ~/my-project
./target/release/flow-local handoff export renew-loan --repo ~/my-project | flow handoff check
./target/release/flow-local handoff delete renew-loan --repo ~/my-project
```

You do not need Harness if you already have a v1 file: `flow-local handoff save --repo ~/my-project < handoff.json`. Saving, replacing and deleting show the content and ask you to type `yes`. Only the latest handoff per task is kept in `~/.flow-local/handoffs`, until you replace or delete it. Use `export` first to keep an older one. It writes JSON v1 to stdout and may contain private content.

To continue, review the exported handoff before sharing it with the next agent along with `$flow-handoff continue`. Check the actual code and stop any session still writing to the worktree. A handoff does not contain uncommitted code, so deleting the worktree can lose it. See [limits and access](docs/architecture/security.md).

## Architecture & extensibility

Agents are the part you can replace. Project context is the part FLOW keeps. The code is split along that line so that adding an agent does not mean rewriting the workspace.

```mermaid
flowchart TD
    Desk["Desk<br/>Tauri + React"] --> Core["Core: flow-local<br/>Rust"]
    Desk --> Adapters["Agent adapters"]
    Adapters --> Agents["Cloud and local agents<br/>one worktree each by default"]
    Clients["MCP clients"] --> MCP["MCP over stdio<br/>read-only"]
    MCP --> Core
    Core --> Handoff["Handoff store<br/>on your disk"]
    Core --> Model["llama-server<br/>loopback only"]
    Core -. optional .-> Harness["FLOW Harness<br/>separate repository"]
```

| Part | Role | Status |
|---|---|---|
| Desk | Worktrees, agents, terminal, diff review and commits | Partial: usable, still in progress |
| Core (`flow-local`) | Code search, context and cited answers | Main features done; exact search across repositories is partial |
| MCP | Read-only search, context and status for approved clients | Done |
| Handoff | Saves the latest state of a task on your machine | Partial: save, review and export |
| [FLOW Harness](https://github.com/baodhg/FLOW-Harness) | Rules, plans and memory for agents, in its own repository | Integration done, optional |

### Built to extend

What the code does today:

- **One adapter contract.** [`adapter.rs`](desk/src/agent_launch/adapter.rs) defines what an adapter can declare. Adding a command-line agent means registering it there, writing one module beside it, and testing it with a fake CLI.
- **Capabilities are opt-in.** Each adapter declares only what its agent has: launch options, model discovery, session resume, MCP delivery and its MCP configuration file. FLOW does not guess the rest.
- **Normalized activity and conversations.** [`agent_protocol.rs`](src/agent_protocol.rs) defines shared activity and conversation events that do not depend on any agent's own format.
- **Configuration is separate from running sessions.** [`registry.rs`](desk/src/agents/registry.rs) holds agent settings and models. [`supervisor.rs`](desk/src/agents/supervisor.rs) runs and stops sessions.
- **One core.** The command line, the MCP server and Desk all use the `flow-local` library in [`src/`](src/lib.rs), so filtering and search rules live in one place.

What is still a direction:

- Hooks, session history and token usage are not part of the adapter contract. Each has its own reader and needs separate work for a new agent.
- Adapters are compiled into FLOW. You cannot install one as a plugin.
- Handoffs are saved and reviewed by you. No agent picks one up on its own.

Read the [architecture](docs/architecture/overview.md) and [security model](docs/architecture/security.md) (in Vietnamese).

### Your data

For `flow-local`:

- It only connects to loopback addresses, without a proxy and without following redirects.
- It skips key and environment files, and hides lines that look like secrets. The filter lowers the risk but cannot catch everything.
- It does not store an index or history on disk. It saves MCP access and handoffs only after you confirm.

For Desk:

- Cloud agents you run send code to their providers. Desk names the provider for each agent, and the [adapter table](#agent-adapters-available-today) lists them. MCP servers you add can also receive data.
- Desk checks github.com for a new version by default. It does not send your version, operating system or a machine ID, and you can turn the check off.
- While its window is visible, Desk reads the pull request and CI state of the branch you are viewing from github.com through your `gh` login. GitHub sees the repository, the branch name and the pushed commit IDs. You can turn this off.
- Connection checks are off by default. When you turn them on, Desk sends one ping to `1.1.1.1` every 10 seconds while it runs, even with the window closed. Cloudflare, which runs that address, sees your IP address.
- Settings and up to 200 inbox items are stored on your machine. Terminal content stays in memory.

FLOW Harness is optional. With it, context includes your project's rules, plans and memory.

## Benchmarks

Measured on one machine, not across platforms: an Apple M6 with 32 GB of memory.

| Measurement | Result | Conditions |
|---|---|---|
| Desk size | 19.6 MiB | Release app bundle of `45a04692` with symbols stripped, 2026-12-31 |
| Time until Desk is usable | 366 ms median of nine launches | Build `8aafb84`, 2026-12-26, macOS 27.3, on power, Docker Desktop and Orca open, a four-file test repository. The first launch after building was slower |
| Correct answers from `ask` | 51/60 | Build `7ec47e2`, Qwen3.6 35B-A3B UD-IQ4_XS, default settings, 2026-12-26 |
| Citations matching the source text | 116/116 | Same run as above |

These numbers belong to those builds, and current builds can differ. A matching citation does not mean the conclusion is right: some wrong answers cited real lines. The [roadmap](docs/product/roadmap.md) has the full method and the failures.

## Roadmap

None of these are available yet:

- Adapters for more agents.
- A measured gate for agents that use a model on your machine. Desk can run one through opencode, but its success rate and its resistance to instructions hidden in code are not measured.
- Continue a task from another agent's plan and handoff.
- The same interface in your browser, served from localhost.

Each milestone has a measured gate. See the [full roadmap](docs/product/roadmap.md) (in Vietnamese).

## Contributing

Issues and pull requests are welcome in English or Vietnamese. Start with the [contributing guide](CONTRIBUTING.md) and follow the [code of conduct](CODE_OF_CONDUCT.md). Report vulnerabilities privately, as described in the [security policy](SECURITY.md).

Most internal documents are in Vietnamese. The [documentation index](docs/README.md) lists them all.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
