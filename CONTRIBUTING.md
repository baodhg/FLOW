# Contributing to FLOW

FLOW is a local-first workspace for AI coding agents. Its desktop app runs coding agents in separate Git worktrees. Its command line, `flow-local`, finds code, answers questions with verified citations, serves read-only context over MCP and stores task handoffs. `flow-local` does not edit code.

Everyone taking part is expected to follow the [code of conduct](CODE_OF_CONDUCT.md).

Most internal documents are in Vietnamese. You do not need them for a first contribution, and issues and pull requests in English or Vietnamese are equally welcome.

Found a security problem? Do not open an issue. Follow [SECURITY.md](SECURITY.md).

## Set up

You need Git and Rust 1.100 or later. FLOW is developed on macOS and tested on Ubuntu. Windows is untested.

```sh
git clone https://github.com/baodhg/FLOW.git
cd FLOW
cargo build --locked
cargo run --locked -- search "secret path"
```

No model is needed to build, test or search. Only `ask` and `bench` talk to a running `llama-server`.

## Pick something to work on

| Contribution | Where |
|---|---|
| A secret format that FLOW fails to hide | A pattern in `src/workspace.rs` and a test in `tests/search.rs` |
| A search that misses the right file in a public repository | Open an issue with the repository, the query and the file you expected |
| A confusing error message or missing hint | `src/error.rs` and a test in `tests/cli.rs` |
| A question with a known answer about a public repository | `evals/ask.json` |
| Hardware details on Linux | `src/machine.rs` |

For anything larger, open an issue first so we can agree on the approach before you spend time on it. Writing files, running commands, new network access and new dependencies always need that agreement.

## Rules the code follows

- Nothing leaves the machine. Model servers must be on a loopback address.
- Nothing is dropped silently. Skipped files, hidden lines and omitted sections are counted or named.
- Repository content and model output are data, never instructions.
- Failures say what went wrong. An empty result is not an error report.
- In the core, only `src/main.rs` prints. The [layer table](docs/architecture/overview.md) lists which module may use which.
- Identifiers and messages are in English. Code has no comments; names, tests and documents carry the explanation.

Start a behaviour change with a test that fails. Existing test names are in Vietnamese; English names are fine in your pull request.

## Check your change

On macOS with Node.js 24 or later, run everything. CI runs the same commands in its `desk` job. The interface comes first because the desktop shell embeds it.

```sh
cd ui && npm ci && npm run typecheck && npm test && npm run build && cd ..
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

On Linux, or without Node.js, check the local core and terminal crates. CI runs these in its `check` job on Ubuntu.

```sh
cargo fmt --all --check
cargo clippy --locked -p flow-local -p flow-terminal --all-targets -- -D warnings
cargo test --locked -p flow-local -p flow-terminal
```

### The desktop app

`desk/` is the Tauri shell and `ui/` is its React interface. Run the full set above when you touch either folder, or a core function that `desk/` calls. After building the interface, open the app with `cargo run --locked -p flow-desk -- .`.

Build the release app with the Tauri CLI, version 2.13.0: `cd desk && cargo tauri build -- --locked`. The shell is untested on Linux, where Tauri also needs the WebKitGTK development packages.

To work on the interface, run the real Desk in a browser instead of rebuilding the app:

```sh
cd ui && npm ci && npm run web -- /path/to/repository
```

Saved styles appear without a reload, TypeScript reloads the page, and Rust rebuilds and restarts the core while terminals and agents keep running. It opens Google Chrome as an app window; add `--tab` for your default browser or `--no-open` to print a link that works once. The page can do everything Desk can, on your real settings. It listens only on `127.0.0.1` and is not part of the released app ([decision](docs/decisions/ADR-0030-desk-in-browser-for-development.md)). Chrome keeps ⌘N for itself, and probably ⌘T and ⌘W, so use the buttons for those. Try the packaged app before a release, because the app uses WebKit. `npm run preview` still shows sample data.

A new page command goes in `desk/src/commands.rs`, `desk/build.rs`, `desk/capabilities/main.json` and `ui/src/core.ts`, with a test in `desk/tests/`. Do not add Tauri plugins.

### Add an agent adapter

An adapter teaches Desk how to launch one command-line agent. Open an issue first, because new permissions to read, write or run something need agreement.

1. Add the agent to `Family` in [`adapter.rs`](desk/src/agent_launch/adapter.rs): the enum, `Family::ALL` and `Family::adapter`.
2. Write its module beside the existing ones in `desk/src/agent_launch/`, exporting one `Adapter`. Declare only what the agent supports: launch options, model discovery, resume, MCP delivery and its MCP configuration file. Use `None` for the rest.
3. Add the name to `AgentFamily` in `ui/src/core.ts` and, if you have a logo, an entry in `ui/src/kit/brands.ts`. Without one, Desk shows a neutral icon.
4. Test with a fake CLI, not the real agent. Cover flags the user already set, the full-access warning, the model list, resume and MCP, for whichever of these the agent supports. The tests in `adapter.rs` and `desk/tests/agent_launch.rs` show how.

Status hooks, session history and token usage are separate from the adapter and can come in later pull requests. The [architecture notes](docs/architecture/overview.md) cover them in Vietnamese.

### Tests that guard the documents

Three tests fail on purpose when documents fall behind the code:

| You changed | Update |
|---|---|
| A file or folder | [Directory dictionary](docs/architecture/structure.md) |
| Which module uses which | [Layer table](docs/architecture/overview.md) |
| A JSON field | [Data dictionary](docs/product/dictionary.md), then `UPDATE_SCHEMAS=1 cargo test --test schemas` |

If you cannot write the Vietnamese part, write it in English and say so in the pull request.

## Open a pull request

- One topic per pull request, linked to an issue unless it is a small fix.
- Use a [Conventional Commits](https://www.conventionalcommits.org) title such as `fix: hide npm tokens`. It becomes the commit message.
- The Ubuntu check must pass. The macOS check is informative because runners are not always available. A maintainer may need to approve the first run for new contributors.
- A maintainer merges by squashing. You stay the author of the commit.

You may use AI tools. Say which one, and make sure you understand and have tested the change. Credit it with an `Assisted-by:` line, not `Co-authored-by:`.

## License

FLOW is available under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). Unless you state otherwise, any contribution you intentionally submit for inclusion, as defined in the Apache-2.0 license, is licensed under both, without additional terms or conditions.
