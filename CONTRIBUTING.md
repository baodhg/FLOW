# Contributing to FLOW

FLOW is a coding assistant that runs entirely on your own machine. Today it answers questions about code with verified citations, finds code, assembles context for a model and benchmarks local models. It does not edit code yet.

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

A new page command goes in `desk/src/commands.rs`, `desk/build.rs`, `desk/capabilities/main.json` and `ui/src/core.ts`, with a test in `desk/tests/`. Do not add Tauri plugins.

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
