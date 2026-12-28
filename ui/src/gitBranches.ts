import type { Branches, GitAction } from "./core";

export type BranchPurpose = "switch" | "merge" | "rebase";

export interface BranchOption {
  key: string;
  label: string;
  isNew?: boolean;
  isRemote?: boolean;
  heldBy?: string;
  action: GitAction;
}

const localNameOf = (remote: string) => remote.slice(remote.indexOf("/") + 1);
const matches = (name: string, query: string) => query.toLowerCase().split(/\s+/).every((part) => name.toLowerCase().includes(part));

export function branchOptions({ local, remote }: Branches, current: string | null, purpose: BranchPurpose, text: string): BranchOption[] {
  const query = text.trim();
  const names = new Set(local.map(({ name }) => name));
  const actionOf = (branch: string): GitAction => (purpose === "rebase" ? { kind: "rebase", onto: branch } : { kind: purpose, branch });
  const here = local.filter(({ name }) => name !== current && matches(name, query))
    .map(({ name, worktree }): BranchOption => ({ key: name, label: name, heldBy: purpose === "switch" ? worktree ?? undefined : undefined, action: actionOf(name) }));
  const far = remote.filter((name) => matches(name, query) && (purpose !== "switch" || !names.has(localNameOf(name))))
    .map((name): BranchOption => ({ key: `remote:${name}`, label: name, isRemote: true, action: purpose === "switch" ? { kind: "create_branch", name: localNameOf(name), from: name } : actionOf(name) }));
  const isNew = purpose === "switch" && query !== "" && !/\s/.test(query) && !names.has(query);
  return [...here, ...far, ...(isNew ? [{ key: "new:", label: query, isNew: true, action: { kind: "create_branch", name: query, from: null } } satisfies BranchOption] : [])];
}

export const remotePlace = (address: string) =>
  address.replace(/^[a-z+]+:\/\//, "").replace(/^[^@/\s]+@/, "").replace(/^([^/:]+):(?!\d+\/)/, "$1/").replace(/\.git$/, "");

const DOING: Record<GitAction["kind"], string> = {
  switch: "Đang đổi nhánh", create_branch: "Đang tạo nhánh", merge: "Đang merge", rebase: "Đang rebase", cherry_pick: "Đang cherry-pick", revert: "Đang revert", continue: "Đang tiếp tục", abort: "Đang huỷ",
  resolve: "Đang chọn bản", stash: "Đang stash", unstash: "Đang lấy stash", fetch: "Đang fetch", pull: "Đang pull", push: "Đang push",
};
export const doingLabel = ({ kind }: GitAction) => DOING[kind];
