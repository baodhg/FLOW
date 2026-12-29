import type { WorkTab } from "./workspaceLayout.ts";
import { t } from "./language.ts";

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

const COPY_PATH: MenuSpec = { id: "copy-path", get label() { return t("copyPath"); } };

function ownOf({ kind, isPreview, isRunning }: TabMenuInput): MenuSpec[] {
  if (kind === "file") return [{ id: "keep", label: t("keepTab"), disabled: !isPreview, tip: isPreview ? undefined : t("tabIsAlreadyKept") }, COPY_PATH, { id: "copy-relative", label: t("copyRelativePath") }];
  if (kind === "agent") return [{ id: "stop", label: t("stopAgent"), disabled: !isRunning, tip: isRunning ? undefined : t("agentIsNoLongerRunning") }, { id: "copy-branch", label: t("copyBranchName") }];
  if (kind === "command") return [{ id: "stop", label: t("stopCommand"), disabled: !isRunning, tip: isRunning ? undefined : t("commandIsNoLongerRunning") }];
  if (kind === "terminal") return [{ id: "lower", label: t("moveToBottomPanel") }];
  return [{ id: "copy-branch", label: t("copyBranchName") }];
}

export function tabMenu(input: TabMenuInput): MenuSpec[] {
  const own = ownOf(input);
  return [
    { id: "close", label: t("close"), badge: "⌘W" },
    { id: "close-others", label: t("closeOtherTabs"), disabled: !input.hasOthers, tip: input.hasOthers ? undefined : t("noOtherTabsInThisGroup") },
    { id: "close-right", label: t("closeTabsToTheRight"), disabled: !input.hasRight, tip: input.hasRight ? undefined : t("noTabsToTheRight") },
    { id: "close-tree", label: t("closeTabsOfThisWorktree") },
    { id: "split-row", label: t("splitRight"), badge: "⌘\\", startsGroup: true },
    { id: "split-column", label: t("splitDown"), badge: "⇧⌘\\" },
    ...own.map((item, index) => (index === 0 ? { ...item, startsGroup: true } : item)),
  ];
}

export function treeMenu({ hasTabs, hasBranch }: { hasTabs: boolean; hasBranch: boolean }): MenuSpec[] {
  return [
    { id: "agent", label: t("newAgentSession"), badge: "⌘N" },
    { id: "diff", label: t("viewDiff") },
    { ...COPY_PATH, startsGroup: true },
    { id: "copy-branch", label: t("copyBranchName"), disabled: !hasBranch, tip: hasBranch ? undefined : t("worktreeHasNoCurrentBranch") },
    { id: "close-tree", label: t("closeAllTabsOfTheWorktree"), disabled: !hasTabs, tip: hasTabs ? undefined : t("thisWorktreeHasNoTabs"), startsGroup: true },
  ];
}

export function sessionMenu({ isRunning }: { isRunning: boolean }): MenuSpec[] {
  return [
    { id: "open", label: t("open") },
    { id: "stop", label: t("stopAgent"), disabled: !isRunning, tip: isRunning ? undefined : t("agentIsNoLongerRunning") },
    { id: "forget", label: t("removeFromList"), disabled: isRunning, tip: isRunning ? t("stopTheAgentFirst") : undefined },
    { id: "copy-branch", label: t("copyBranchName"), startsGroup: true },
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
  const missing = isElsewhere ? t("fileIsOnAnotherBranch") : isDeleted && t("fileWasDeleted");
  const unread = isSecret && t("mayContainSecrets");
  const mine: Pick<MenuSpec, "badge" | "tip"> = owner ? { badge: owner, tip: t("onlyLinesByOwner", { owner }) } : {};
  const writes: MenuSpec[] = [
    { id: "discard", label: "Discard Changes", isDanger: true, ...mine, ...off(!canDiscard && t("noUnstagedChanges")) },
    ...(canStage || !canUnstage ? [{ id: "stage", label: "Stage Changes", ...mine, ...off(!canStage && t("noUnstagedChanges")) }] : []),
    ...(canUnstage ? [{ id: "unstage", label: "Unstage Changes" }] : []),
    ...(canIgnore ? [{ id: "ignore", label: "Add to .gitignore" }] : []),
  ];
  return [
    { id: "open-changes", label: "Open Changes" },
    { id: "open-file", label: "Open File", ...off(missing || unread || (isHidden && t("fileTabsDoNotOpenDotfiles"))) },
    { id: "open-head", label: "Open File (HEAD)", ...off(isElsewhere ? t("fileIsOnAnotherBranch") : unread || (headPath === undefined && t("notInHeadYet"))) },
    ...(isElsewhere ? [] : writes.map((item, index) => (index === 0 ? { ...item, startsGroup: true } : item))),
    { id: "reveal", label: "Reveal in Finder", startsGroup: true, ...off(missing) },
    { id: "show-in-files", label: "Reveal in Explorer View", ...off(missing) },
    { id: "copy-path", label: "Copy Path", startsGroup: true },
    { id: "copy-relative", label: "Copy Relative Path" },
  ];
}
