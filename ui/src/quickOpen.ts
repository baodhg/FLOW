import { fold } from "./kit/fold.ts";
import { pathIn } from "./searchHits.ts";

export interface QuickQuery {
  isCommands: boolean;
  text: string;
  words: string[];
  line: number | undefined;
}

export interface ListedFile {
  path: string;
  name: string;
  folder: string;
  foldedPath: string;
  nameStart: number;
}

export interface TreeFiles {
  worktree: string;
  owner: string;
  files: ListedFile[];
}

export interface FileMatch {
  worktree: string;
  owner: string;
  file: ListedFile;
  rank: number;
}

export interface Section<T> {
  title: string;
  total: number;
  items: { item: T; rank: number }[];
}

const LINE_SUFFIX = /:(\d*)(?::\d*)?$/;

export function parseQuery(query: string): QuickQuery {
  const isCommands = query.startsWith(">");
  const suffix = isCommands ? null : LINE_SUFFIX.exec(query);
  const text = (isCommands ? query.slice(1) : query.slice(0, suffix?.index)).trim();
  return { isCommands, text, words: fold(text).split(/\s+/).filter(Boolean), line: suffix?.[1] ? Math.max(1, Number(suffix[1])) : undefined };
}

function rankFolded(name: string, full: string, words: string[]): number | undefined {
  if (words.length === 0 || name === words.join(" ")) return 0;
  if (!words.every((word) => full.includes(word))) return undefined;
  if (name.startsWith(words[0]!)) return 1;
  return words.every((word) => name.includes(word)) ? 2 : 3;
}

export function rankOf(name: string, rest: string, words: string[]): number | undefined {
  const folded = fold(name);
  return rankFolded(folded, `${fold(rest)}/${folded}`, words);
}

export function filesOf(paths: string[]): ListedFile[] {
  return paths.map((path) => {
    const slash = path.lastIndexOf("/");
    const foldedPath = fold(path);
    return { path, name: path.slice(slash + 1), folder: path.slice(0, Math.max(0, slash)), foldedPath, nameStart: foldedPath.lastIndexOf("/") + 1 };
  });
}

export function matchFiles(trees: TreeFiles[], words: string[], opened: Set<string>, limit: number): { items: FileMatch[]; total: number } {
  const items: FileMatch[] = [];
  let total = 0;
  const isBefore = (one: FileMatch, other: FileMatch) => one.rank < other.rank || (one.rank === other.rank && one.file.path.length < other.file.path.length);
  for (const { worktree, owner, files } of trees) {
    const foldedOwner = fold(owner);
    const wanted = words.filter((word) => !foldedOwner.includes(word));
    for (const file of files) {
      if (!wanted.every((word) => file.foldedPath.includes(word)) || !words.some((word) => file.foldedPath.includes(word))) continue;
      if (opened.has(pathIn(worktree, file.path))) continue;
      total += 1;
      const rank = rankFolded(file.foldedPath.slice(file.nameStart), `${foldedOwner}/${file.foldedPath}`, words) ?? 3;
      const match = { worktree, owner, file, rank };
      if (items.length === limit && !isBefore(match, items[limit - 1]!)) continue;
      const at = items.findIndex((kept) => isBefore(match, kept));
      items.splice(at < 0 ? items.length : at, 0, match);
      if (items.length > limit) items.pop();
    }
  }
  return { items, total };
}

export function sectionsOf<T>(sections: Section<T>[]): Section<T>[] {
  return sections.filter(({ items }) => items.length > 0).sort((one, other) => one.items[0]!.rank - other.items[0]!.rank);
}
