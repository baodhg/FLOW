import type { ReactNode } from "react";
import { hasMoved, trailText } from "../branchTrail";
import type { BranchStatus } from "../core";
import { AgentBrandIcon, ClockIcon, DiffIcon, FileIcon, FolderIcon, TerminalIcon } from "../kit";
import { colorOf } from "../worktreeColors";
import { commandName, commandText, commandsOf } from "../worktreeCommands";
import type { WorkTab } from "../workspaceLayout";
import { centreSet } from "../workspaceState";
import { AgentFace } from "./AgentParts";
import { CommandState } from "./CommandTab";
import type { TabFace } from "./TabGroups";
import type { ShownAgent } from "./useAgents";
import type { useTerminals } from "./useTerminals";
import type { WorktreeLookup } from "./worktreeLookup";
import { ownTrail, placeLabel } from "./worktrees";
import { t } from "../language";

interface FaceInput {
  trees: WorktreeLookup;
  sessions: ShownAgent[];
  branches: BranchStatus[];
  pastTitles: ReadonlyMap<string, string>;
  terminals: ReturnType<typeof useTerminals>;
}

export const commandAt = (sessions: ShownAgent[], terminal: number) => sessions.flatMap((session) => commandsOf(session).map((command) => ({ session, command }))).find(({ command }) => command.terminal === terminal);

export function tabFaces({ trees, sessions, branches, pastTitles, terminals }: FaceInput): (tab: WorkTab) => TabFace {
  const { branchOf, branchHere, isFolder } = trees;
  const lastOf = (worktree: string) => branchOf(worktree).split("/").at(-1)!;
  const order = trees.choices.flatMap(({ id }) => (id === null ? [] : [id]));
  const tipOf = (session: ShownAgent) => {
    const status = ownTrail(session, sessions, branches);
    return status && hasMoved(status) ? trailText(status) : branchHere(session);
  };
  const agentFace = (session: ShownAgent | undefined, worktree: string): TabFace => {
    if (!session) return { icon: <AgentBrandIcon family={null} />, name: "agent" };
    const icon: ReactNode = <AgentFace session={session} />;
    const title = session.resumed_title;
    if (title) return { icon, name: `${session.name}: ${title}`, tip: t("continueTitleDetails", { title, details: tipOf(session) }) };
    return { icon, name: session.name, detail: lastOf(worktree), tip: tipOf(session) };
  };
  const faceOf = (tab: WorkTab): TabFace => {
    const branch = branchOf(tab.worktree);
    switch (tab.kind) {
      case "diff":
        if (tab.branch !== undefined) return { icon: <DiffIcon />, name: tab.branch, tip: `Diff ${tab.branch}` };
        if (isFolder(tab.worktree)) return { icon: <FolderIcon />, name: branch, groupedName: t("changedFilesWorkspace"), tip: t("changedFilesInBranch", { branch }) };
        return { icon: <DiffIcon />, name: branch, groupedName: "Diff", tip: `Diff ${branch}` };
      case "file": {
        const { name, folder } = placeLabel(tab.worktree, tab.path);
        return { icon: <FileIcon path={tab.path} />, name: tab.revision ? `${name} (${tab.revision})` : name, tip: [branch, [folder, name].filter(Boolean).join("/")].join("\n") };
      }
      case "history": {
        const title = pastTitles.get(tab.session) || t("pastSessions");
        return { icon: <ClockIcon />, name: title, tip: title };
      }
      case "agent":
        return agentFace(sessions.find(({ id }) => id === tab.session), tab.worktree);
      case "command": {
        const command = commandAt(sessions, tab.terminal)?.command;
        return { icon: command ? <CommandState command={command} /> : <TerminalIcon />, name: command ? commandName(command.kind) : t("commandWorkspace"), detail: lastOf(tab.worktree), tip: command && `${commandName(command.kind)} ${commandText(command)}` };
      }
      case "terminal": {
        const pane = terminals.at(centreSet(tab.id), tab.worktree).active;
        return { icon: <TerminalIcon />, name: (pane && terminals.session(pane)?.snapshot().process) || "terminal", detail: lastOf(tab.worktree) };
      }
    }
  };
  return (tab) => ({ ...faceOf(tab), group: { key: tab.worktree, label: lastOf(tab.worktree), tip: branchOf(tab.worktree), color: colorOf(tab.worktree, order) } });
}
