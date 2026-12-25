import { useEffect, useState } from "react";
import { listFiles } from "../core";
import { FileLists } from "../fileLists";
import type { TreeListing } from "../fileLists";

const NOTHING: ReadonlyMap<string, TreeListing> = new Map();

export function useFileLists(root: string | undefined, worktrees: string[], isOpen: boolean): ReadonlyMap<string, TreeListing> {
  const [entries, setEntries] = useState(NOTHING);
  const [lists] = useState(() => new FileLists(async (worktree) => (await listFiles(worktree)).data, setEntries));
  const key = JSON.stringify(worktrees);
  useEffect(() => {
    if (isOpen && root !== undefined) lists.want(root, JSON.parse(key) as string[]);
  }, [lists, root, key, isOpen]);
  useEffect(() => {
    if (!isOpen) lists.rest();
  }, [lists, isOpen]);
  return entries;
}
