import type { ContextAttachment } from "./agentWorkflow.ts";
import { failureReason } from "./core.ts";
import type { LocalChanges } from "./core.ts";

const COMMIT_LENGTH = 12;

function editsOf({ staged, unstaged }: LocalChanges, path: string): string {
  const reports = [staged, unstaged];
  if (reports.some(({ files, omitted }) => [...files, ...omitted].some((file) => file.path === path))) return "this file has uncommitted changes.";
  return reports.some(({ truncated }) => truncated) ? "uncommitted changes unknown, too many changes to list." : "this file has no uncommitted changes.";
}

function originOf(changes: LocalChanges, path: string): string {
  const branch = changes.branch === null ? "detached" : `branch ${changes.branch}`;
  const commit = changes.head === null ? "no commit yet" : `commit ${changes.head.slice(0, COMMIT_LENGTH)}`;
  return `Git: ${branch}, ${commit}; ${editsOf(changes, path)}`;
}

export async function withOrigins(attachments: ContextAttachment[], read: (() => Promise<LocalChanges>) | undefined): Promise<ContextAttachment[]> {
  if (attachments.every(({ file }) => file === undefined)) return attachments;
  let describe: (path: string) => string;
  try {
    const changes = await read?.();
    describe = (path) => (changes ? originOf(changes, path) : "Git: this folder is not a Git worktree.");
  } catch (reason) {
    const problem = failureReason(reason);
    describe = () => `Git: state could not be read: ${problem}`;
  }
  return attachments.map((attachment) => (attachment.file === undefined ? attachment : { ...attachment, origin: describe(attachment.label) }));
}
