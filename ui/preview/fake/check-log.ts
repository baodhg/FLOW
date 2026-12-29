import type { CheckLog, LogLine } from "../../src/core.ts";

const line = (kind: LogLine["kind"], text: string, omitted = 0): LogLine => ({ kind, text, omitted });

const sample: CheckLog = {
  lines: [
    line("group", "Run rustup toolchain install stable --profile minimal"),
    ...Array.from({ length: 24 }, (_, index) => line("text", `info: downloading component ${index + 1} of 24`)),
    line("redacted", ""),
    line("warning", "Node.js 20 actions are deprecated."),
    line("group", "Run cargo clippy --locked --all-targets -- -D warnings"),
    line("text", "    Checking login v0.2.0 (/home/runner/work/app/app)"),
    line("text", "error[E0425]: cannot find value `wait` in this scope"),
    line("text", "  --> src/login.rs:12:19"),
    line("text", "   |"),
    line("text", "12 |     retry(5, wait)"),
    line("text", "   |              ^^^^ not found in this scope"),
    line("text", `note: ${"candidate ".repeat(60)}`, 1200),
    line("text", ""),
    line("text", "error: could not compile `login` (lib) due to 1 previous error"),
    line("error", "Process completed with exit code 101."),
    ...Array.from({ length: 12 }, (_, index) => line("text", `Post job cleanup, step ${index + 1}`)),
  ],
  omitted_before: 318,
  omitted_after: 0,
};

export const handlers = {
  read_check_log: async ({ page }: Record<string, unknown>) => {
    await new Promise((resolve) => setTimeout(resolve, 600));
    if (String(page).endsWith("/job/2")) throw { error: { code: "workspace_unreadable", message: "GitHub has no log for this job, or it has expired: gh: HTTP 404", hint: null, causes: [] }, meta: { request_id: "preview" } };
    return sample;
  },
};
