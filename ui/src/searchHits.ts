import type { ExactHit, SearchOptions } from "./core";

const LEAD = 20;

export interface LineMark {
  start: number;
  end: number;
  isCurrent?: boolean;
}

export interface LinePart {
  text: string;
  mark?: "current" | "other";
}

export interface OwnerHits {
  owner: string;
  count: number;
  files: { path: string; indexes: number[] }[];
}

export function mergeSearchHits(existing: ExactHit[], incoming: ExactHit[]): ExactHit[] {
  const unique = new Map<string, ExactHit>();
  for (const hit of [...existing, ...incoming]) {
    const key = `${hit.repository}\0${hit.path}\0${hit.start_line}\0${hit.start_column}\0${hit.end_line}\0${hit.end_column}`;
    unique.set(key, hit);
  }
  const compareText = (one: string, other: string) => (one < other ? -1 : one > other ? 1 : 0);
  return [...unique.values()].sort(
    (one, other) =>
      compareText(one.path, other.path) ||
      one.start_line - other.start_line ||
      one.start_column - other.start_column ||
      one.end_line - other.end_line ||
      one.end_column - other.end_column ||
      compareText(one.repository, other.repository),
  );
}

export function lineParts(text: string, marks: LineMark[]): LinePart[] {
  const letters = Array.from(text);
  const parts: LinePart[] = [];
  let at = 0;
  for (const { start, end, isCurrent } of [...marks].sort((one, other) => one.start - other.start)) {
    const from = Math.max(at, start - 1);
    if (end - 1 <= from) continue;
    if (from > at) parts.push({ text: letters.slice(at, from).join("") });
    parts.push({ text: letters.slice(from, end - 1).join(""), mark: isCurrent ? "current" : "other" });
    at = end - 1;
  }
  if (at < letters.length) parts.push({ text: letters.slice(at).join("") });
  return parts;
}

export function snippetParts({ text, start_column, end_column }: ExactHit): LinePart[] {
  const letters = Array.from(text);
  const indent = Math.max(0, letters.findIndex((letter) => letter.trim() !== ""));
  const from = Math.max(Math.min(indent, start_column - 1), start_column - 1 - LEAD);
  const parts = lineParts(letters.slice(from).join(""), [{ start: start_column - from, end: end_column - from }]);
  return from > indent && parts[0] ? [{ ...parts[0], text: `…${parts[0].text}` }, ...parts.slice(1)] : parts;
}

export function byOwner(hits: ExactHit[]): OwnerHits[] {
  const owners = new Map<string, Map<string, number[]>>();
  hits.forEach(({ repository, path }, index) => {
    const files = owners.get(repository) ?? new Map<string, number[]>();
    owners.set(repository, files.set(path, [...(files.get(path) ?? []), index]));
  });
  return [...owners].map(([owner, files]) => ({
    owner,
    count: [...files.values()].reduce((sum, indexes) => sum + indexes.length, 0),
    files: [...files].map(([path, indexes]) => ({ path, indexes })),
  }));
}

export const nameIn = (worktree: string, path: string): string => (path.startsWith(`${worktree}/`) ? path.slice(worktree.length + 1) : path);
export const pathIn = (worktree: string, name: string): string => (worktree === "." ? name : `${worktree}/${name}`);

export const fileSourceKey = (root: string | undefined, worktree: string, path: string): string => JSON.stringify([root, worktree, path]);

export function searchRequest(root: string | undefined, query: string, options: SearchOptions) {
  const wanted = query.trim();
  return root && wanted && options.scope?.length ? { root, query: wanted, options } : undefined;
}
