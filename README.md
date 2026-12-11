# FLOW Harness

[![npm](https://img.shields.io/npm/v/flow-harness)](https://www.npmjs.com/package/flow-harness)
[![npm downloads](https://img.shields.io/npm/dm/flow-harness)](https://npm-stat.com/charts.html?package=flow-harness)
[![GitHub stars](https://img.shields.io/github/stars/baodhg/FLOW)](https://github.com/baodhg/FLOW)
[![CI](https://github.com/baodhg/FLOW/actions/workflows/ci.yml/badge.svg)](https://github.com/baodhg/FLOW/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/npm/l/flow-harness)](LICENSE)

English · [Tiếng Việt](https://github.com/baodhg/FLOW/blob/main/docs/README.vi.md)

A workflow skill pack and CLI for coding agents. FLOW Harness, or FLOW for short, takes an agent from explore through plan and execute to post, and keeps what it learns about each project inside that project.

It is neutral by design: it assumes no stack, language or commit style, and measures conventions from the repository instead.

Works with Claude Code, Codex and Gemini CLI. Requires Node.js 20 or later.

> **Language:** the guided setup follows your system language, English or Vietnamese. The skills and other CLI messages are currently written in Vietnamese. Agents can follow them whatever language you chat in, but you will read Vietnamese output from most `flow` commands.

## Why you can trust it

This is a young project from one maintainer, so here is what you can check for yourself before installing:

- **No npm dependencies and no install scripts.** Nothing else is pulled in, and `npm install` runs no code from this package.
- **Verifiable builds.** Releases are built and published by GitHub Actions with [provenance](https://docs.npmjs.com/generating-provenance-statements/), linking the package to the exact public commit. After installing, run `npm audit signatures` in your project to verify it.
- **Nothing leaves your machine unless you opt in.** `flow stat` counts which skills you use, per agent: from local Claude Code and Codex history, and for any other agent (Gemini CLI, Antigravity, Cursor, Grok…) from a one-line `flow mark` that each skill runs as it loads. Anonymous sharing of those counts is off by default; `flow stat share preview` shows the exact payload before you turn it on, and `flow stat share forget` deletes what was sent. See [SECURITY.md](SECURITY.md#what-this-tool-touches).
- **Nothing changes without you seeing it.** The guided setup lists every change before applying it, and `flow install --dry` previews the same work.
- **Measured, not claimed.** `evals/` runs fixed tasks through a real agent and records tokens, tool calls and pass rate per release; see [evals/results/BASELINE.md](https://github.com/baodhg/FLOW/blob/main/evals/results/BASELINE.md). Between 1.0.4 and 1.1.0 a multi-file feature used 36% fewer input tokens, and the pass rate rose from 15/18 to 18/18.
- **Easy to try and remove.** `flow install --scope project` affects one repository and stays out of git; `flow uninstall --scope project` removes it again.

See [SECURITY.md](SECURITY.md) for what the tool touches and its limits.

## Install

```bash
npx flow-harness
```

The guided setup asks which agents and skills you want, shows every change it will make, and writes nothing until you confirm. It then installs the package globally so the `flow` command stays available. Press `Ctrl+C` at any point to leave without changes.

Prefer to install it yourself? `npm install` only places the package on your machine and runs no install scripts:

```bash
npm install -g flow-harness
flow setup
```

For scripts and CI, `flow install` never asks anything:

```bash
flow install --agents claude,codex --skills core
```

| `flow install` flag | Effect |
|---|---|
| `--scope user\|project` | Machine-wide, the default, or only the current repository. `--dir path` picks another repository |
| `--agents a,b` | Only these agents: `claude`, `codex`, `gemini`. Default: all |
| `--skills a,b` | Only these skills, or `core` for the main workflow. `flow` is always included, and skills you leave out are removed. Default: all |
| `--adopt` | Move old copied FLOW skills to `.trash` and link the installed package instead, so skills always match `flow --version` |
| `--dry` | Show what would change without writing anything |
| `--no-bridge` | Skip the block in the global instruction files |
| `--hooks` | Optional: add hooks that restore state after context compaction, and block writes to the protected branches of the repository a command targets and direct reads of `.env` files |

Global instruction files and agent settings are backed up before the first write.

### Machine-wide or one project

By default the skills work in every repository on your machine. To use them in one repository only, choose **Only this project** in `flow setup`, or run this inside the repository:

```bash
flow install --scope project
flow uninstall --scope project
```

The `flow` command stays installed on your machine either way, because the skills call it. A project install is private to you: every file it adds is listed in `.git/info/exclude`, so `git status` stays clean and your team sees no change. It never edits a file git already tracks.

| Tool | Skills | Instructions | Hooks |
|---|---|---|---|
| Claude Code | `.claude/skills/` | `CLAUDE.local.md` | `.claude/settings.local.json` |
| Codex | `.agents/skills/` | none | none |
| Gemini CLI | `.agents/skills/`, loaded only in a trusted folder | none | none |

Codex and Gemini CLI get no instruction block in project scope. They have no private instruction file that keeps your team's `AGENTS.md` or `GEMINI.md` in effect, and FLOW will not edit those files. Slash commands for those tools are only added by a machine-wide install.

## Get started

In a repository you want to use it with:

```bash
flow init
flow where
```

`flow init` measures the repository's conventions and creates `.flow/`. That directory stays on your machine: it is excluded through `.git/info/exclude`, so it never reaches a commit. Then work with your agent as usual; it loads the `flow` skill to learn what to read first.

## Upgrade and uninstall

```bash
npm install -g flow-harness@latest
flow install
```

Skills, hooks and the instruction block live in one place. Once the user install has them, `flow install --scope project` adds none of its own and removes those an older project install left, so each hook runs once. After moving to another machine, rerun `flow install --hooks`; if the original location is gone, hooks look for the package on `PATH` first and only then in `~/.local/share`.

To uninstall, run `flow uninstall` first. In the opposite order, the skills and the instruction block stay behind in your agent configuration.

```bash
flow uninstall
npm uninstall -g flow-harness
```

### Command name conflict

The Flow type checker (`flow-bin`) also provides a `flow` command, and both have `flow check`.

- In `package.json` scripts, `flow` resolves to the project's `node_modules/.bin`.
- In a shell, `flow` is whichever comes first on your `PATH`. Check with `flow --version`.
- If `flow-bin` is installed globally, `npm install -g` fails with `EEXIST`. Remove one of the two, because npm will not overwrite another package's command.

## How conventions are resolved

Every value in `.flow/profile.json` records its source in `_sources`. Later layers win:

1. The pack's neutral defaults
2. Your preferences in `~/.agent-flow/user.json`
3. Conventions measured from the repository, and its own instruction files
4. Decisions you make when asked

What your team can see follows the team, and what only you can see follows you. A blank project adopts your preferences as its conventions, while a repository with an existing team keeps the team's.

## How FLOW solves a task

Every task goes through four steps. The size of the task decides how many of them it needs, and the last one is never skipped, because that is where the real measurements happen. Each step leans on a command that does the mechanical part, so the agent spends its turns on judgment.

```
explore  →  plan  →  execute  →  post
find the     split it    do the tasks,   verify, accept for real,
scope and    into        test first,     review the whole branch,
what exists  checkable   one commit      update context, hand over
             tasks       each
```

| Step | What the agent runs | What it gets back |
|---|---|---|
| Start | `flow brief --path <files> --task "…"` | Matching rules, module context, open plans, gates and the closest memories, capped at 3 KB |
| Size | `flow size --path <files>` | S, M or L with the reasons, the impact score, and whether you must approve the plan |
| Explore | `flow dup find "<intent>"` | Code that already does it, before anything new is written |
| Execute | `flow task next <plan>` | The next task, and helpers this plan already created |
| Post | `flow post --check` | Verify (full when the size is L), hygiene, module context and open tasks in one table; nonzero exit on any failure |
| Review | `flow review pack` | Tasks, acceptance, rules, tool results and the diff for a fresh reviewer, without the writer's reasoning |
| Learn | `flow ledger repeats` | Friction met in more than one plan, with a rule, gate, memory or skill change to fix it for good |

| Size | Signs | Path |
|---|---|---|
| S | One module, a few files, no money, auth, schema or contract | Change it, then `flow-post` |
| M | Several files or modules, needs steps | `flow-explore` → `flow-plan` → `flow-execute` → `flow-post` |
| L | Several repositories, money, auth, schema, events, critical rules | As M, and you approve the plan in chat |

A plan needs your approval when it is size L, when its impact score passes `impact.humanReviewAt`, or when it touches a high or critical risk area.

### Skill index

Invoke a skill with `/flow-x` in Claude Code, `/flow:x` in Gemini CLI and `/prompts:flow-x` in Codex. Agents also load them on their own when the situation matches.

**Main path**

| Skill | Use it when | You might say | Main commands | Next |
|---|---|---|---|---|
| `flow` | Before any code work in a repository with `.flow/` | "what do I read first", "project rules" | `flow where`, `flow rules find` | the step for the task size |
| `flow-explore` | The work may spread across modules or repositories, or touches money, auth, schema or events | "look first", "how far does this reach", "does this exist" | `flow dup find`, `flow gates --print explore` | `flow-plan`, or `flow-post` for size S |
| `flow-plan` | The work needs several steps or your approval | "write a plan", "split the tasks" | `flow plan new`, `flow plan decide`, `flow plan status` | `flow-execute` |
| `flow-execute` | A plan is approved, or you resume after a break | "start", "carry on", "run all tasks" | `flow task next`, `flow check --staged`, `flow task done` | `flow-post` |
| `flow-post` | You are about to call the work done, open a PR or hand over, even for a one-line fix | "is it done", "close it", "open the PR" | `flow verify --full`, `flow check --base`, `flow doctor` | — |

**Quality**

| Skill | Use it when | You might say | Main commands | Next |
|---|---|---|---|---|
| `flow-test` | Writing or judging tests, or a green result you do not trust | "test first", "why is it still green" | the repository's own test runner, `testBudget` | back to the step you came from |
| `flow-review` | You need eyes that did not write the change | "review this diff", "is there duplicate code" | `flow rules find --changed`, `flow dup check` | fix blocking items, then continue |
| `flow-runbook` | A person or agent must run a procedure by hand and read the result | "steps for QA", "data fix script", "release steps" | `flow runbook new`, `flow runbook lint` | `flow-post` |

**Knowledge**

| Skill | Use it when | You might say | Main commands | Next |
|---|---|---|---|---|
| `flow-context` | A module has no context document, or the document disagrees with the code | "document this module" | `flow context new`, `flow context coverage` | the step you came from |
| `flow-learn` | You correct how the agent works, or a root cause is found | "remember this", "from now on", "add a rule" | `flow rules new`, `flow memory new` | — |
| `flow-sync` | You return after a while or pulled many changes | "is the context still right", "sync" | `flow sync`, `flow context stale`, `flow sync --mark` | `flow-context` for missing modules |

**Joining a project**

| Skill | Use it when | You might say | Main commands | Next |
|---|---|---|---|---|
| `flow-init` | Bringing a project into the workflow for the first time | "set this repo up", "I just joined this project" | `flow fingerprint`, `flow init`, `flow onboard` | `flow-secrets`, then `flow` |
| `flow-secrets` | Checking for keys, passwords or personal data, or reading `.env` safely | "did we leak a key", "scan for secrets" | `flow secrets scan`, `flow secrets env` | — |

**Support**

| Skill | Use it when | You might say | Main commands | Next |
|---|---|---|---|---|
| `flow-worktree` | Two or more lines of work share a repository | "run these in parallel", "hotfix while this is open" | `flow wt new`, `flow wt done` | the step for each line of work |
| `flow-report` | You need a report of real work done | "daily report", "standup", "weekly summary" | `flow report collect` | — |
| `flow-sessions` | Finding a session of another agent, or handing work over when quota runs out | "find my last Codex session", "continue in Claude" | `flow sessions` | the step the session was in |

**Specialist**

| Skill | Use it when | You might say | Main commands | Next |
|---|---|---|---|---|
| `blender-craft` | Building, exporting or reviewing 3D models with Blender for a game or website | "model this", "export glb", "the faces are black" | scripts inside the skill | — |

## Versions and upgrades

- Releases are made by release-please from the commits on `main`: `feat` raises the minor version, `fix` the patch version, and a breaking change marked with `!` the major version. The git tag `vX.Y.Z` is the source of truth; nobody edits the version by hand.
- Skills are linked to the installed package, so they always match `flow --version`. Do not edit installed skills; change them here and release. `flow install --adopt` turns old copied skills back into links.
- `branches.protected` blocks direct pushes and deletion; pull requests into the branch stay open. `branches.ownerOnly` also blocks opening a pull request against the branch, and agents leave merging into it to the owner. A version 1 profile, where `protected` did both, keeps its behaviour: `flow onboard refresh` copies those branches into `ownerOnly` and raises it to version 2.
- Each repository records which FLOW version last wrote its `.flow/`. `flow doctor` reports a repository written by an older version, hooks installed twice or pointing at another install, and copied skills.
- From 1.0.0 these are stable and change only in a major release: skill names, `flow` commands and their flags, the `.flow/profile.json` format, the hook command format and the instruction block.

## The `.flow/` directory

Each repository gets its own local copy. It is never committed and is not mentioned in code, commits or pull requests.

```
.flow/
  profile.json    machine-readable configuration
  PROJECT.md      project overview
  services.md     service map
  coverage.md     generated context coverage
  contracts.md    shared contracts
  consumed/       how this repo uses external services
  reference/      shared standards
  assets/         diagrams and reference images
  rules/          one rule per file, with a generated INDEX.md
  memory/         how to work here, with a generated INDEX.md
  plans/          active/ and shipped/
  gates/          checklists by type of change
  handoff/        runbooks and handover documents
  dup/            duplicate-code baseline
  secrets/        watched hashes and adjudications
  runs/           run results
```

Each module can also have a `CONTEXT.md` next to its code, which is not committed either.

## Commands

Run `flow help` for the full syntax. The main groups are:

| Group | Commands |
|---|---|
| Setup | `setup`, `install`, `uninstall`, `fingerprint`, `onboard`, `user`, `where`, `init`, `exclude`, `doctor`, `reindex` |
| Knowledge | `brief`, `size`, `rules`, `memory`, `context`, `gates`, `sync`, `ledger` |
| Secrets | `secrets scan`, `secrets env`, `secrets watch`, `secrets allow` |
| Duplicates | `dup find`, `dup check`, `dup baseline`, `dup report`, `dup allow` |
| Workflow | `plan`, `task`, `runbook`, `wt`, `verify`, `check`, `post`, `review`, `commitmsg`, `prmsg` |
| Usage | `stat`, `stat --global`, `stat share on\|off\|status\|preview` |
| Hooks | `hook pretool`, `hook session` |
| Self-check | `selftest`, `provenance` |

## Projects teach, the pack generalises

Project-specific knowledge such as names, code, figures, incidents, domain terms and data stays in that project's `.flow/` and never enters the pack. Only a principle generalised into common practice may be added, rewritten in new words with examples from a fictional domain. Agents do not edit the pack during a task; they propose the change and wait for your approval. See the `flow-learn` skill.

## Contributing

From a clone, `node install.mjs` accepts the same flags as `flow install`, plus `--uninstall`.

```bash
npm test
node bin/flow.mjs selftest
node bin/flow.mjs provenance --against <project directory>
```

`selftest` checks the standards for skills, templates and gates. `provenance` measures verbatim overlap between the pack and the project you compare it with. See [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md) and [CHANGELOG.md](CHANGELOG.md).

## Trademarks and third-party software

This is an independent project. It is not affiliated with, sponsored by or endorsed by Anthropic, OpenAI or Google. Claude and Claude Code are trademarks of Anthropic, Codex is a trademark of OpenAI, and Gemini is a trademark of Google; these names are used only to say which products the tool works with.

`gitleaks` is an optional tool and is not bundled: if it is on your machine, `flow secrets scan` also calls it, and otherwise that layer is skipped.

## Find and hand off agent sessions

Run `flow sessions` in a project to browse its locally saved Codex, Claude Code, agy and Gemini CLI sessions (all worktrees included) in one tab per agent, and resume with the original agent in full-access mode (no permission prompts, no sandbox); `--all` lists every project. `flow sessions mcp` exposes bounded history search and reads to MCP clients for handoffs across agents. See [session handoff](docs/session-handoff.md) ([Tiếng Việt](docs/session-handoff.vi.md)) for setup, examples, quota and privacy considerations.

## License

[MIT](LICENSE)
