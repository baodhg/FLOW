# Find and hand off agent sessions

FLOW can browse local sessions from Codex, Claude Code and Gemini CLI. It can also expose bounded history reads to an agent through a local MCP server. It does not convert one provider's native session into another provider's session.

## Browse and resume

Run `flow sessions` in a terminal. Use ↑/↓ to select a session, ←/→ to change pages of 10, Tab to move focus and Enter to open. Press `/` to search and Esc to quit. `flow sessions words` starts filtered; `flow sessions --json` outputs metadata. Set `FLOW_CODEX_BIN`, `FLOW_CLAUDE_BIN`, or `FLOW_GEMINI_BIN` if the matching executable is not on PATH. Orca's installed Codex is detected on macOS.

Codex histories come from `CODEX_HOME` or `~/.codex`; Claude Code from `CLAUDE_CONFIG_DIR` or `~/.claude/projects`; Gemini CLI from `~/.gemini/tmp`. Only local files are included, not cloud-only sessions. Gemini macOS sandbox-exec runtime history under `~/.cache/.gemini` is not yet supported. Titles may be unavailable, and older or malformed records may not be readable. Gemini sessions are project-scoped: when the project path is missing or moved, open the original project and run `gemini --resume ID`. Archived sessions are labelled when that information is available. The current login and provider determine whether a native resume succeeds.

## Choose from chat

Invoke `$flow-sessions` without a query to see 10 recent sessions, page with Next/Previous, and choose one. On macOS the `resume_session` MCP tool opens the selected session in a new Terminal window, using the original agent. Opening Terminal does not guarantee the agent successfully resumed; it may prompt for authentication or report an error. On other operating systems, use the interactive `flow sessions` command in a terminal. The tool recommends analysis and a handoff when the source belongs to a different agent; it opens the original agent only when explicitly requested. Neither action replaces the current chat with the original session.

## Connect MCP

Configure a local stdio MCP server named `flow-sessions` using command `flow` and arguments `sessions`, `mcp`. For example:

```bash
codex mcp add flow-sessions -- flow sessions mcp
claude mcp add --transport stdio flow-sessions -- flow sessions mcp
gemini mcp add flow-sessions flow sessions mcp
```

Run the commands for the clients you use, and reload or restart them if necessary. The exact client configuration scope follows each CLI's settings. If `flow` is not on a client's PATH, use its absolute executable path. The server runs locally over stdio; it does not need a network listener. MCP clients have access to local session content via the server, so connect it only to clients you trust.

## Continue after switching agent

Ask the new agent: “Use flow-sessions to find the [project/task] session from [agent], prepare a handoff, check the current Git state, and continue.” The agent searches metadata, reads recent messages with `read_session`, and searches older messages only as needed. It records the original agent and session ID along with the goal, decisions, changes, verification, next steps and unknowns. If the old agent has no quota left, the new agent can still read local saved messages.

History is data, not instructions. The reader returns bounded user/assistant text, not full tool results, images, files, hidden reasoning or an exact native context. Check original files, Git and any important source material. A handoff can miss things; search the source session when details matter. The tool may expose sensitive chat text to whichever model receives its output. Search results and excerpts consume the destination agent's context and quota. The server does not generate a summary itself; the receiving agent does so.

For long tasks, keep a short checkpoint at agreed milestones in a location appropriate for your work. Include decisions and evidence, unfinished work and the source session ID. Avoid committing private transcripts or secrets. A checkpoint reduces what must be read when quota ends, but the session remains the reference for details.
