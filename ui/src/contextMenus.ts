import type { WorkTab } from "./workspaceLayout.ts";

export interface MenuSpec {
  id: string;
  label: string;
  badge?: string;
  disabled?: boolean;
  tip?: string;
  startsGroup?: boolean;
  isDanger?: boolean;
}

interface TabMenuInput {
  kind: WorkTab["kind"];
  isPreview: boolean;
  hasOthers: boolean;
  hasRight: boolean;
  isRunning: boolean;
}

const COPY_PATH: MenuSpec = { id: "copy-path", label: "Sao chép đường dẫn" };

function ownOf({ kind, isPreview, isRunning }: TabMenuInput): MenuSpec[] {
  if (kind === "file") return [{ id: "keep", label: "Giữ tab", disabled: !isPreview, tip: isPreview ? undefined : "Tab đã được giữ" }, COPY_PATH, { id: "copy-relative", label: "Sao chép đường dẫn tương đối" }];
  if (kind === "agent") return [{ id: "stop", label: "Dừng agent", disabled: !isRunning, tip: isRunning ? undefined : "Agent không còn chạy" }, { id: "copy-branch", label: "Sao chép tên nhánh" }];
  if (kind === "command") return [{ id: "stop", label: "Dừng lệnh", disabled: !isRunning, tip: isRunning ? undefined : "Lệnh không còn chạy" }];
  if (kind === "terminal") return [{ id: "lower", label: "Đưa xuống khung dưới" }];
  return [{ id: "copy-branch", label: "Sao chép tên nhánh" }];
}

export function tabMenu(input: TabMenuInput): MenuSpec[] {
  const own = ownOf(input);
  return [
    { id: "close", label: "Đóng", badge: "⌘W" },
    { id: "close-others", label: "Đóng tab khác", disabled: !input.hasOthers, tip: input.hasOthers ? undefined : "Không có tab khác trong nhóm" },
    { id: "close-right", label: "Đóng tab bên phải", disabled: !input.hasRight, tip: input.hasRight ? undefined : "Không có tab bên phải" },
    { id: "close-tree", label: "Đóng các tab cùng cây" },
    { id: "split-row", label: "Chia sang phải", badge: "⌘\\", startsGroup: true },
    { id: "split-column", label: "Chia xuống dưới", badge: "⇧⌘\\" },
    ...own.map((item, index) => (index === 0 ? { ...item, startsGroup: true } : item)),
  ];
}

export function treeMenu({ hasTabs, hasBranch }: { hasTabs: boolean; hasBranch: boolean }): MenuSpec[] {
  return [
    { id: "agent", label: "Phiên agent mới", badge: "⌘N" },
    { id: "diff", label: "Xem diff" },
    { ...COPY_PATH, startsGroup: true },
    { id: "copy-branch", label: "Sao chép tên nhánh", disabled: !hasBranch, tip: hasBranch ? undefined : "Worktree không có nhánh hiện tại" },
    { id: "close-tree", label: "Đóng các tab của cây", disabled: !hasTabs, tip: hasTabs ? undefined : "Cây này chưa có tab", startsGroup: true },
  ];
}

export function sessionMenu({ isRunning }: { isRunning: boolean }): MenuSpec[] {
  return [
    { id: "open", label: "Mở" },
    { id: "stop", label: "Dừng agent", disabled: !isRunning, tip: isRunning ? undefined : "Agent không còn chạy" },
    { id: "forget", label: "Bỏ khỏi danh sách", disabled: isRunning, tip: isRunning ? "Dừng agent trước" : undefined },
    { id: "copy-branch", label: "Sao chép tên nhánh", startsGroup: true },
    COPY_PATH,
  ];
}

export interface FileMenuInput {
  canStage: boolean;
  canUnstage: boolean;
  canDiscard: boolean;
  canIgnore: boolean;
  isDeleted: boolean;
  isHidden: boolean;
  isSecret: boolean;
  headPath?: string;
  owner?: string;
  isElsewhere?: boolean;
}

export function fileMenu({ canStage, canUnstage, canDiscard, canIgnore, isDeleted, isHidden, isSecret, headPath, owner, isElsewhere = false }: FileMenuInput): MenuSpec[] {
  const off = (reason: string | undefined | false): Pick<MenuSpec, "disabled" | "tip"> => (reason ? { disabled: true, tip: reason } : {});
  const missing = isElsewhere ? "Tệp ở nhánh khác" : isDeleted && "Tệp đã bị xoá";
  const unread = isSecret && "Có thể chứa secret";
  const mine: Pick<MenuSpec, "badge" | "tip"> = owner ? { badge: owner, tip: `Chỉ dòng của ${owner}` } : {};
  const writes: MenuSpec[] = [
    { id: "discard", label: "Discard Changes", isDanger: true, ...mine, ...off(!canDiscard && "Không có thay đổi chưa stage") },
    ...(canStage || !canUnstage ? [{ id: "stage", label: "Stage Changes", ...mine, ...off(!canStage && "Không có thay đổi chưa stage") }] : []),
    ...(canUnstage ? [{ id: "unstage", label: "Unstage Changes" }] : []),
    ...(canIgnore ? [{ id: "ignore", label: "Add to .gitignore" }] : []),
  ];
  return [
    { id: "open-changes", label: "Open Changes" },
    { id: "open-file", label: "Open File", ...off(missing || unread || (isHidden && "Tab tệp không mở dotfile, lockfile và tệp build")) },
    { id: "open-head", label: "Open File (HEAD)", ...off(isElsewhere ? "Tệp ở nhánh khác" : unread || (headPath === undefined && "Chưa có trong HEAD")) },
    ...(isElsewhere ? [] : writes.map((item, index) => (index === 0 ? { ...item, startsGroup: true } : item))),
    { id: "reveal", label: "Reveal in Finder", startsGroup: true, ...off(missing) },
    { id: "show-in-files", label: "Reveal in Explorer View", ...off(missing) },
    { id: "copy-path", label: "Copy Path", startsGroup: true },
    { id: "copy-relative", label: "Copy Relative Path" },
  ];
}
