import type { FolderChanges } from "../../src/core";

export const plainFolder = "/preview/plain-folder";

export const changes = (): FolderChanges => ({
  files: [
    { path: "src/worker.ts", status: "modified", changed_at: Date.now() - 45_000, sessions: [5, 6] },
    { path: "notes.md", status: "added", changed_at: Date.now() - 90_000, sessions: [5] },
  ],
  omitted: { hidden: 2, secret_path: 1, build_directory: 4 },
  capped: 0,
  agents: 2,
});
