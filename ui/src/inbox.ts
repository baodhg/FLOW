import type { InboxItem, InboxKind, WorktreeChoice } from "./core";
import { t } from "./language.ts";

export type InboxFilter = "all" | InboxKind;

const MAX_TOASTS = 3;
const KINDS: Record<InboxKind, string> = { get waiting() { return t("needsYou"); }, get done() { return t("finished"); }, get failed() { return t("error"); }, get release() { return t("newVersion"); } };

export const kindLabel = (kind: InboxKind): string => KINDS[kind];

export function filterInbox(items: InboxItem[], filter: InboxFilter): InboxItem[] {
  return items.filter((item) => filter === "all" || item.kind === filter).sort((left, right) => right.at - left.at || right.id - left.id);
}

export const unreadIds = (items: InboxItem[]): number[] => items.filter((item) => !item.read).map(({ id }) => id);

export function arrivals(before: InboxItem[] | undefined, items: InboxItem[]): InboxItem[] {
  if (!before) return [];
  const last = Math.max(0, ...before.map(({ id }) => id));
  const release = before.find((item) => item.kind === "release");
  return items.filter((item) => !item.read && (item.kind === "release" ? item.version !== release?.version : item.id > last));
}

export function mergeToasts(shown: InboxItem[], items: InboxItem[], fresh: InboxItem[]): InboxItem[] {
  const unread = new Set(unreadIds(items));
  const kept = shown.filter(({ id }) => unread.has(id) && !fresh.some((item) => item.id === id));
  return [...kept, ...fresh].slice(-MAX_TOASTS);
}

export function treeLabel(path: string, trees: WorktreeChoice[]): string {
  const folder = path.split("/").at(-1) || path;
  const repository = trees.find((tree) => tree.path === path)?.repository;
  return repository === undefined || repository === folder ? folder : `${repository}/${folder}`;
}

export function mutedChoices(trees: WorktreeChoice[], muted: string[]): string[] {
  return [...new Set([...trees.map(({ path }) => path), ...muted])];
}
