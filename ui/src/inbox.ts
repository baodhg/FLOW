import type { InboxItem, InboxKind, WorktreeChoice } from "./core";

export type InboxFilter = "all" | InboxKind;

const KINDS: Record<InboxKind, string> = { waiting: "Chờ bạn", done: "Xong", failed: "Lỗi" };

export const kindLabel = (kind: InboxKind): string => KINDS[kind];

export function filterInbox(items: InboxItem[], filter: InboxFilter): InboxItem[] {
  return items.filter((item) => filter === "all" || item.kind === filter).sort((left, right) => right.at - left.at || right.id - left.id);
}

export const unreadIds = (items: InboxItem[]): number[] => items.filter((item) => !item.read).map(({ id }) => id);

export function arrivals(before: InboxItem[] | undefined, items: InboxItem[]): InboxItem[] {
  if (!before) return [];
  const last = Math.max(0, ...before.map(({ id }) => id));
  return items.filter((item) => item.id > last && !item.read);
}

export function treeLabel(path: string, trees: WorktreeChoice[]): string {
  const folder = path.split("/").at(-1) || path;
  const repository = trees.find((tree) => tree.path === path)?.repository;
  return repository === undefined || repository === folder ? folder : `${repository}/${folder}`;
}

export function mutedChoices(trees: WorktreeChoice[], muted: string[]): string[] {
  return [...new Set([...trees.map(({ path }) => path), ...muted])];
}
