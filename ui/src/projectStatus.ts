import { flowLevels } from "./mcpServers.ts";
import type { FlowAccess, McpAccess } from "./mcpServers.ts";
import { count } from "./format.ts";
import { labels, t } from "./language.ts";

export type HarnessStatus =
  | { state: "missing" }
  | { state: "not_initialised" | "unsupported"; version: string }
  | { state: "failed"; reason: string }
  | { state: "ready"; version: string; rules: number };

export interface StatusText {
  value: string;
  title: string;
  detail: string;
}

type Level = FlowAccess["level"];
const BREADTH: Level[] = ["none", "local", "standard", "extended", "unreadable"];
const TITLES = labels({ none: "noAgentReadsThroughMcp", local: "localAgentsReadThroughMcp", standard: "agentsReadThroughMcp", extended: "agentsReadThroughMcp", unreadable: "cannotReadMcpPermissions" });
const DETAILS = labels({ none: "grantAccessFromTheTerminal", local: "onlyClientsWithTheLocalKey", standard: "standardSharesCodeAndRules", extended: "extendedSharesPlansAndMemory", unreadable: "accessIsUnknownUntilRead" });

export function accessText({ access, unread_repos }: McpAccess): StatusText & { level: Level; rows: [string, string][] } {
  const widest = Math.max(-1, ...access.map(({ level }) => BREADTH.indexOf(level)), unread_repos.length > 0 ? BREADTH.indexOf("unreadable") : -1);
  if (widest < 0) return { level: "none", value: t("noRepos"), title: t("noRepos"), detail: t("mcpAccessIsGrantedPerRepo"), rows: [] };
  const level = BREADTH[widest]!;
  const isMixed = access.length + unread_repos.length > 1 && level !== "unreadable";
  return {
    level,
    value: flowLevels[level],
    title: isMixed ? t("mcpAccessByRepo") : TITLES[level]!,
    detail: isMixed ? t("mcpAccessIsGrantedPerRepo") : DETAILS[level]!,
    rows: [
      ...access.map(({ root, level, problem }): [string, string] => [root, problem ? `${flowLevels[level]}: ${problem}` : flowLevels[level]]),
      ...unread_repos.map(({ path, reason }): [string, string] => [path, reason ? `${t("unreadable")}: ${reason}` : t("unreadable")]),
    ],
  };
}

export function harnessText(status: HarnessStatus): StatusText {
  switch (status.state) {
    case "missing":
      return { value: t("harnessMissing"), title: t("harnessMissing"), detail: t("flowProgramNotOnPath") };
    case "not_initialised":
      return { value: t("harnessNotInitialised"), title: t("harnessNotInitialised"), detail: t("harnessVersionWithoutProfile", { version: status.version }) };
    case "unsupported":
      return { value: t("harnessUnsupported"), title: t("harnessUnsupported"), detail: t("harnessVersionNotSupported", { version: status.version }) };
    case "failed":
      return { value: t("harnessFailed"), title: t("harnessFailed"), detail: status.reason };
    case "ready":
      return { value: status.version, title: t("usingProjectRules"), detail: t("countRulesForThisRepo", { count: count(status.rules) }) };
  }
}
