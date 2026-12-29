import type { ReactNode } from "react";
import { AskIcon, CodeSearchIcon, CommentIcon, DiffIcon, FileIcon, IconButton, OverviewIcon, SettingsIcon, WorkspaceIcon } from "../kit";
import { t } from "../language";

export type View = "workspace" | "overview" | "settings";
export type RightPanel = "files" | "search" | "ask" | "changes" | "comments";

export const VIEWS: Record<View, { title: string; icon: ReactNode; shortcut: string }> = {
  workspace: { title: "Workspace", icon: <WorkspaceIcon />, shortcut: "⌘1" },
  overview: { get title() { return t("overview"); }, icon: <OverviewIcon />, shortcut: "⌘2" },
  settings: { get title() { return t("settings"); }, icon: <SettingsIcon />, shortcut: "⌘," },
};

export const RIGHT_PANELS: Record<RightPanel, { title: string; icon: ReactNode; shortcut: string }> = {
  files: { get title() { return t("files"); }, icon: <FileIcon />, shortcut: "⇧⌘E" },
  search: { get title() { return t("codeSearch"); }, icon: <CodeSearchIcon />, shortcut: "⇧⌘F" },
  ask: { get title() { return t("askCode"); }, icon: <AskIcon />, shortcut: "⌃⌘I" },
  changes: { get title() { return t("changes"); }, icon: <DiffIcon />, shortcut: "⇧⌘R" },
  comments: { get title() { return t("comments"); }, icon: <CommentIcon />, shortcut: "⇧⌘M" },
};

export function ActivityRail({ view, onView }: { view: View; onView: (view: View) => void }) {
  const item = (id: View) => (
    <IconButton label={VIEWS[id].title} shortcut={VIEWS[id].shortcut} data-tip-side="right" aria-current={id === view ? "page" : undefined} onClick={() => onView(id)}>
      {VIEWS[id].icon}
    </IconButton>
  );
  return (
    <nav className="ws-rail" aria-label={t("views")}>
      {item("workspace")}
      {item("overview")}
      <i />
      {item("settings")}
    </nav>
  );
}

export function RightIcons({ shown, comments, onPick, lead }: { shown: RightPanel | undefined; comments: number; onPick: (panel: RightPanel) => void; lead?: ReactNode }) {
  return (
    <nav className="ws-rail ws-rail-right" aria-label={t("rightPanels")}>
      {lead}
      {(Object.keys(RIGHT_PANELS) as RightPanel[]).map((id) => (
        <IconButton key={id} label={RIGHT_PANELS[id].title} shortcut={RIGHT_PANELS[id].shortcut} data-tip-side="left" aria-pressed={id === shown} onClick={() => onPick(id)}>
          {RIGHT_PANELS[id].icon}
          {id === "comments" && comments > 0 && <b>{comments}</b>}
        </IconButton>
      ))}
    </nav>
  );
}
