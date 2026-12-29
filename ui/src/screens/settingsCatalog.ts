import { fold } from "../kit";
import { LANGUAGES, t } from "../language.ts";

export type SettingValue = string | number | boolean;
export type SettingId = keyof typeof SETTINGS;
export type Overrides = Record<string, unknown>;

interface Base {
  label: string;
  detail: string;
  keywords?: string;
}
interface Choice extends Base {
  kind: "choice";
  initial: string;
  options: { value: string; label: string }[];
}
interface Toggle extends Base {
  kind: "toggle";
  initial: boolean;
}
interface Amount extends Base {
  kind: "amount";
  initial: number;
  min: number;
  max: number;
  step: number;
  unit: string;
}
interface Text extends Base {
  kind: "text";
  initial: string;
  placeholder: string;
  check: (value: string) => string | undefined;
}
export type Setting = Choice | Toggle | Amount | Text;

const LOOPBACK = /^(127(?:\.\d{1,3}){3}|\[::1\]):(\d{1,5})$/;

export function checkEndpoint(value: string): string | undefined {
  const parts = LOOPBACK.exec(value);
  if (!parts) {
    return /^[\d.]+:\d+$/.test(value)
      ? t("thisAddressIsNotOnThis")
      : t("enterAnIpAddressAndPort");
  }
  const host = parts[1]!;
  if (host !== "[::1]" && host.split(".").some((part) => Number(part) > 255 || String(Number(part)) !== part)) return t("invalidIpAddressEachPartIs");
  const port = Number(parts[2]);
  return port >= 1 && port <= 65535 ? undefined : t("portMustBeFrom1To");
}

const define = <T extends Record<string, Setting>>(settings: T) => settings;

export const SETTINGS = define({
  "appearance.language": {
    kind: "choice",
    get label() { return t("language"); },
    get detail() { return t("appliesToTheInterfaceDialogsAnd"); },
    get keywords() { return t("languageKeywords"); },
    initial: "en",
    options: LANGUAGES,
  },
  "appearance.theme": {
    kind: "choice",
    get label() { return t("theme"); },
    get detail() { return t("systemFollowsTheOperatingSystem"); },
    get keywords() { return t("themeDarkLightAppearanceColor"); },
    initial: "system",
    options: [
      { value: "system", get label() { return t("systemSettingsCatalog"); } },
      { value: "light", get label() { return t("light"); } },
      { value: "dark", get label() { return t("dark"); } },
    ],
  },
  "appearance.motion": {
    kind: "choice",
    get label() { return t("motion"); },
    get detail() { return t("reducedOpensPanelsAtOnceAnd"); },
    get keywords() { return t("motionAnimationEffects"); },
    initial: "system",
    options: [
      { value: "system", get label() { return t("systemSettingsCatalog"); } },
      { value: "reduce", get label() { return t("reduced"); } },
    ],
  },
  "appearance.code_size": {
    kind: "amount",
    get label() { return t("codeFontSize"); },
    get detail() { return t("appliesToCodeAndDiffs"); },
    get keywords() { return t("fontSizeCode"); },
    initial: 13,
    min: 11,
    max: 20,
    step: 1,
    unit: "px",
  },
  "appearance.code_wrap": {
    kind: "toggle",
    get label() { return t("wrapLongLines"); },
    get detail() { return t("whenOffScrollSidewaysToRead"); },
    get keywords() { return t("wrapWordHorizontalScroll"); },
    initial: false,
  },
  "layout.status_harness": {
    kind: "toggle",
    get label() { return t("harnessInTheStatusBar"); },
    get detail() { return t("modelSkippedPartsAndSharingLevel"); },
    get keywords() { return t("statusBarBottomVersion"); },
    initial: true,
  },
  "layout.status_machine": {
    kind: "toggle",
    get label() { return t("machineResourcesInTheStatusBar"); },
    get detail() { return t("cpuRamSwapGpuDiskAnd"); },
    get keywords() { return t("statusBarBottomSwapRamCpu"); },
    initial: true,
  },
  "search.match_case": {
    kind: "toggle",
    get label() { return t("matchCase"); },
    get detail() { return t("whenOnSearchingTokenSkipsToken"); },
    keywords: "case Aa",
    initial: false,
  },
  "search.whole_word": {
    kind: "toggle",
    get label() { return t("matchWholeWord"); },
    get detail() { return t("whenOnSearchingTokenSkipsTokenize"); },
    keywords: "whole word",
    initial: false,
  },
  "search.regex": {
    kind: "toggle",
    get label() { return t("useRegularExpression"); },
    get detail() { return t("whenOnTheTextIsA"); },
    keywords: "regex regexp",
    initial: false,
  },
  "context.budget_tokens": {
    kind: "amount",
    get label() { return t("contextBudget"); },
    get detail() { return t("aLargerBudgetMeansALonger"); },
    keywords: "budget token context",
    initial: 8000,
    min: 2000,
    max: 28000,
    step: 1000,
    get unit() { return t("tokenUnit"); },
  },
  "context.chunk_limit": {
    kind: "amount",
    get label() { return t("maximumCodePassages"); },
    get detail() { return t("passagesOverTheBudgetAreStill"); },
    get keywords() { return t("limitChunkPassage"); },
    initial: 12,
    min: 1,
    max: 40,
    step: 1,
    get unit() { return t("passages"); },
  },
  "model.endpoint": {
    kind: "text",
    get label() { return t("modelServerAddress"); },
    get detail() { return t("onlyAddressesOnThisMachineAre"); },
    get keywords() { return t("llamaServerEndpointLoopbackPort"); },
    initial: "127.0.0.1:8080",
    placeholder: "127.0.0.1:8080",
    check: checkEndpoint,
  },
  "harness.enabled": {
    kind: "toggle",
    get label() { return t("useHarnessRulesAndMemory"); },
    get detail() { return t("whenOffFlowStillWorksOnly"); },
    get keywords() { return t("ruleMemoryPlan"); },
    initial: true,
  },
});

export type ModuleId = "updates" | "appearance" | "layout" | "shortcuts" | "search" | "context" | "model" | "harness" | "agent" | "worktree" | "mcp" | "sharing" | "safety" | "data";

export interface Module {
  id: ModuleId;
  title: string;
  detail: string;
  group: string;
  keywords: string;
  settings: SettingId[];
}

const under = (prefix: string) => (Object.keys(SETTINGS) as SettingId[]).filter((id) => id.startsWith(`${prefix}.`));

export const MODULES: Module[] = [
  { id: "appearance", get title() { return t("appearance"); }, get detail() { return t("languageThemeMotionAndCodeText"); }, get group() { return t("personal"); }, keywords: "", settings: under("appearance") },
  { id: "layout", get title() { return t("layout"); }, get detail() { return t("howAreasAreArrangedInThe"); }, get group() { return t("personal"); }, get keywords() { return t("widthColumnSidebar"); }, settings: under("layout") },
  { id: "shortcuts", get title() { return t("keyboardShortcuts"); }, get detail() { return t("shortcutsAvailableNow"); }, get group() { return t("personal"); }, get keywords() { return t("keyboardShortcutKeys"); }, settings: [] },
  { id: "search", get title() { return t("codeSearch"); }, get detail() { return t("theseThreeOptionsArePresetWhenever"); }, get group() { return t("features"); }, keywords: "", settings: under("search") },
  { id: "context", get title() { return t("context"); }, get detail() { return t("howMuchCodeAndHowMany"); }, get group() { return t("features"); }, get keywords() { return t("askQuestionAnswer"); }, settings: under("context") },
  { id: "model", title: "Model", get detail() { return t("modelServerRunningOnThisMachine"); }, get group() { return t("connections"); }, keywords: "", settings: under("model") },
  { id: "harness", title: "FLOW Harness", get detail() { return t("sourceOfProjectRulesPlansAnd"); }, get group() { return t("connections"); }, keywords: "", settings: under("harness") },
  { id: "agent", title: "Agent", get detail() { return t("programsThatRunInAgentSessions"); }, get group() { return t("connections"); }, keywords: "claude codex opencode agy antigravity gemini", settings: [] },
  { id: "worktree", title: "Worktree", get detail() { return t("commandsRunWhenAnAgentWorktree"); }, get group() { return t("connections"); }, get keywords() { return t("setupArchiveCopyShared"); }, settings: [] },
  { id: "mcp", title: "MCP", get detail() { return t("serversSharedByEveryAgentOn"); }, get group() { return t("connections"); }, get keywords() { return t("serverToolClaudeCodexOpencodeUrl"); }, settings: [] },
  { id: "sharing", get title() { return t("mcpSharing"); }, get detail() { return t("whatOtherAgentsCanReadIn"); }, get group() { return t("connections"); }, get keywords() { return t("agentPermissionLocalOnlyStandardExtended"); }, settings: [] },
  { id: "updates", get title() { return t("updatesAndGithub"); }, get detail() { return t("whatDeskReadsFromGithubCom"); }, get group() { return t("system"); }, get keywords() { return t("versionReleaseUpdatePullRequestCi"); }, settings: [] },
  { id: "safety", get title() { return t("safety"); }, get detail() { return t("safeguardsAreAlwaysOnAndCannot"); }, get group() { return t("system"); }, get keywords() { return t("secretLoopbackRedact"); }, settings: [] },
  { id: "data", get title() { return t("settingsData"); }, get detail() { return t("whatDiffersFromTheDefault"); }, get group() { return t("system"); }, get keywords() { return t("jsonResetDefaultCopy"); }, settings: [] },
];

export const SHORTCUTS = [
  { get label() { return t("goToTabWorktreeRepoFile"); }, keys: ["⌘P"] },
  { get label() { return t("findACommand"); }, keys: ["⌘K"] },
  { get label() { return t("openSettings"); }, keys: ["⌘,"] },
  { get label() { return t("toggleSidebar"); }, keys: ["⌘B"] },
  { get label() { return t("nextMatchOrChange"); }, keys: ["⌘G", "F4"] },
  { get label() { return t("previousMatchOrChange"); }, keys: ["⇧⌘G", "⇧F4"] },
  { get label() { return t("resizeWithADividerFocused"); }, keys: ["←", "→"] },
  { get label() { return t("workspaceOverview"); }, keys: ["⌘1", "⌘2"] },
  { get label() { return t("openFolder"); }, keys: ["⌘O"] },
  { get label() { return t("newAgentSession"); }, keys: ["⌘N"] },
  { get label() { return t("filesCodeSearchChangesComments"); }, keys: ["⇧⌘E", "⇧⌘F", "⇧⌘R", "⇧⌘M"] },
  { get label() { return t("askCode"); }, keys: ["⌃⌘I"] },
  { get label() { return t("toggleRightPanel"); }, keys: ["⌥⌘B"] },
  { get label() { return t("toggleBottomPanel"); }, keys: ["⌃`"] },
  { get label() { return t("newTerminal"); }, keys: ["⌃⇧`"] },
  { get label() { return t("splitTabGroupRightDown"); }, keys: ["⌘\\", "⇧⌘\\"] },
  { get label() { return t("closeTab"); }, keys: ["⌘W"] },
];

export const SAFEGUARDS = [
  { get label() { return t("modelsRunOnlyOnThisMachine"); }, get detail() { return t("addressesOutsideThisMachineAreRefused"); } },
  { get label() { return t("skipSensitiveFiles"); }, get detail() { return t("keysCredentialsAndEnvAreNot"); } },
  { get label() { return t("redactLinesThatMayContainSecrets"); }, get detail() { return t("matchedByPatternSoSomeMay"); } },
  { get label() { return t("doNotFollowLinksOutOf"); }, get detail() { return t("symbolicLinksAreNotRead"); } },
];

export const LEVELS = [
  { value: "local_only", get label() { return t("localOnly"); } },
  { value: "standard", get label() { return t("standard"); } },
  { value: "extended", get label() { return t("extended"); } },
] as const;
export type Level = (typeof LEVELS)[number]["value"];

export const SHARED_DATA = [
  { get label() { return t("codePassagesAndProjectRules"); }, from: 1 },
  { get label() { return t("personalMemoryAndInternalPlans"); }, from: 2 },
  { get label() { return t("machineDetails"); }, from: 3 },
  { get label() { return t("detectedSecrets"); }, from: 3 },
];

export const isLevel = (value: unknown): value is Level => LEVELS.some((level) => level.value === value);
export const sharingKey = (repo: string) => `sharing.${repo}`;

export function isUsable(id: string, value: unknown): value is SettingValue {
  if (id.startsWith("sharing.")) return isLevel(value) && value !== "local_only";
  const setting = Object.hasOwn(SETTINGS, id) ? (SETTINGS[id as SettingId] as Setting) : undefined;
  if (!setting) return false;
  if (setting.kind === "toggle") return typeof value === "boolean";
  if (setting.kind === "choice") return setting.options.some((option) => option.value === value);
  if (setting.kind === "text") return typeof value === "string" && setting.check(value) === undefined;
  return typeof value === "number" && Number.isInteger(value) && value >= setting.min && value <= setting.max;
}

export function valueOf(overrides: Overrides, id: SettingId): SettingValue {
  const value = overrides[id];
  return isUsable(id, value) ? value : SETTINGS[id].initial;
}

export function withValue(overrides: Overrides, id: string, value: SettingValue): Overrides {
  const { [id]: _previous, ...rest } = overrides;
  const initial = id.startsWith("sharing.") ? "local_only" : SETTINGS[id as SettingId].initial;
  return value === initial ? rest : { ...rest, [id]: value };
}

export const isOverrides = (value: unknown): value is Overrides => typeof value === "object" && value !== null && !Array.isArray(value);

export function matchesWords(query: string, ...texts: (string | undefined)[]): boolean {
  const haystack = fold(texts.filter(Boolean).join(" "));
  return fold(query).split(/\s+/).filter(Boolean).every((word) => haystack.includes(word));
}
