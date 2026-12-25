import { toFailure } from "./core.ts";
import type { Failure, FileList } from "./core.ts";
import { filesOf } from "./quickOpen.ts";
import type { ListedFile } from "./quickOpen.ts";

export interface TreeListing {
  files?: ListedFile[];
  omitted: Record<string, number>;
  capped: number;
  failure?: Failure;
}

export class FileLists {
  entries: ReadonlyMap<string, TreeListing> = new Map();
  private readonly read: (worktree: string) => Promise<FileList>;
  private readonly onChange: (entries: ReadonlyMap<string, TreeListing>) => void;
  private readonly fresh = new Set<string>();
  private root: string | undefined;
  private turn = 0;

  constructor(read: (worktree: string) => Promise<FileList>, onChange: (entries: ReadonlyMap<string, TreeListing>) => void) {
    this.read = read;
    this.onChange = onChange;
  }

  want(root: string, worktrees: string[]): void {
    if (root !== this.root) {
      this.entries = new Map();
      this.fresh.clear();
      this.root = root;
    }
    this.keep([...this.entries].filter(([worktree]) => worktrees.includes(worktree)));
    for (const worktree of this.fresh) if (!worktrees.includes(worktree)) this.fresh.delete(worktree);
    this.turn += 1;
    void this.readAll(worktrees, this.turn);
  }

  rest(): void {
    this.turn += 1;
    this.fresh.clear();
  }

  private async readAll(worktrees: string[], turn: number): Promise<void> {
    for (const worktree of worktrees) {
      if (this.fresh.has(worktree)) continue;
      const listing = await this.listing(worktree);
      if (turn !== this.turn) return;
      this.fresh.add(worktree);
      this.keep([...this.entries, [worktree, listing]]);
    }
  }

  private async listing(worktree: string): Promise<TreeListing> {
    try {
      const { paths, omitted, capped } = await this.read(worktree);
      return { files: filesOf(paths), omitted, capped };
    } catch (reason) {
      return { omitted: {}, capped: 0, failure: toFailure(reason) };
    }
  }

  private keep(entries: [string, TreeListing][]): void {
    this.entries = new Map(entries);
    this.onChange(this.entries);
  }
}
