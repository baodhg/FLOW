import type { AgentChange, ConfiguredAgent, EnvironmentChange, Permission } from "./core";
import { t } from "./language.ts";

type Words = { words: string[]; problem?: undefined } | { words?: undefined; problem: string };

export interface ArgumentGroup {
  from: number;
  count: number;
  text: string;
}

const CURLY_QUOTES = /[“”‘’„«»]/;
const LONG_DASHES = /^[–—]/;
const PLAIN = /^[\p{L}\p{N}\-_=+:,./@%~]+$/u;
const HIDDEN = /[\p{Cc}\p{Cf}\p{Zl}\p{Zp}\u034f\u115f\u1160\u17b4\u17b5\u180b-\u180f\u2800\u3164\ufe00-\ufe0f\uffa0\u{e0100}-\u{e01ef}]|(?! )\p{Zs}/gu;

function split(text: string, isEscaping: boolean): Words {
  const words: string[] = [];
  let word: string | undefined;
  let quote = "";
  for (let index = 0; index < text.length; index += 1) {
    const character = text[index]!;
    const next = text[index + 1];
    if (quote) {
      if (character === quote) quote = "";
      else if (isEscaping && quote === '"' && character === "\\" && next !== undefined && '"\\$`'.includes(next)) {
        word += next;
        index += 1;
      } else word += character;
    } else if (character === '"' || character === "'") {
      quote = character;
      word ??= "";
    } else if (isEscaping && character === "\\") {
      if (next === undefined) return { problem: t("trailingHasNoCharacterAfterIt") };
      word = (word ?? "") + next;
      index += 1;
    } else if (/\s/.test(character)) {
      if (word !== undefined) words.push(word);
      word = undefined;
    } else if (isEscaping && CURLY_QUOTES.test(character)) {
      return { problem: t("curlyQuoteCharacterIsNotA", { character }) };
    } else if (isEscaping && word === undefined && LONG_DASHES.test(character)) {
      return { problem: t("longDashCharacterIsNotA", { character }) };
    } else word = (word ?? "") + character;
  }
  if (quote) return { problem: t("unclosedQuoteQuote", { quote }) };
  if (word !== undefined) words.push(word);
  return { words };
}

export const splitArguments = (text: string): Words => split(text, true);

export function splitVariables(text: string): { variables: EnvironmentChange[]; problem?: undefined } | { variables?: undefined; problem: string } {
  const { words, problem } = split(text, false);
  if (problem !== undefined) return { problem };
  const pairs = words.map((word) => /^([A-Za-z_][A-Za-z0-9_]*)=([^]*)$/.exec(word));
  if (pairs.some((pair) => pair === null)) return { problem: t("useKeyValue") };
  return { variables: pairs.map((pair) => ({ name: pair![1]!, value: pair![2]! })) };
}

export function readableArgument(word: string): string {
  if (PLAIN.test(word)) return word;
  const shown = word.replaceAll("'", "'\\''").replace(HIDDEN, (character) => `\\u{${character.codePointAt(0)!.toString(16)}}`);
  return `'${shown}'`;
}

export function argumentGroups(words: string[]): ArgumentGroup[] {
  const end = words.indexOf("--");
  const groups: ArgumentGroup[] = [];
  for (let from = 0; from < words.length; ) {
    const next = words[from + 1];
    const isOption = (end === -1 || from < end) && /^-[^-]|^--[^=]+$/.test(words[from]!);
    const count = isOption && next !== undefined && !next.startsWith("-") ? 2 : 1;
    groups.push({ from, count, text: words.slice(from, from + count).map(readableArgument).join(" ") });
    from += count;
  }
  return groups;
}

export const withoutGroup = (words: string[], { from, count }: ArgumentGroup): string[] => words.filter((_, index) => index < from || index >= from + count);

export type AgentEdit = Partial<Omit<Extract<AgentChange, { kind: "agent" }>, "kind" | "name">>;

export function modelChoices(agent: ConfiguredAgent, model = agent.model) {
  const option = agent.set_by_arguments?.includes("model") ? undefined : agent.choices?.model_options?.find(({ id }) => id === model);
  const efforts = option?.efforts ?? agent.choices?.efforts ?? [];
  const fast = agent.family === "codex" ? option?.service_tiers?.includes("priority") === true
    : agent.family === "claude" && option?.fast_mode === true;
  return { efforts, fast };
}

export function agentChange(agent: ConfiguredAgent, edit: AgentEdit): AgentChange {
  const { name, program, model, effort, permission, arguments: words, environment } = agent;
  const changed = edit.model !== undefined && edit.model !== model;
  const resetEffort = changed && effort !== null && !modelChoices(agent, edit.model).efforts.includes(effort);
  return { kind: "agent", name, program, model, effort: resetEffort ? null : effort, permission,
    ...(changed && agent.speed === "fast" ? { speed: "inherit" as const } : {}), arguments: words, environment: environment.map((variable) => ({ name: variable, value: null })), ...edit };
}


export const argumentNotes = ({ desk_sandbox, dropped_arguments, ignored_project_files }: Pick<ConfiguredAgent, "desk_sandbox" | "dropped_arguments" | "ignored_project_files">): string[] => [
  ...(desk_sandbox === null ? [] : [t("sandboxedByDesk")]),
  ...(dropped_arguments.length === 0 ? [] : [t("skipsArguments", { arguments: dropped_arguments.join(", ") })]),
  ...(ignored_project_files.length === 0 ? [] : [t("doesNotReadFilesFromThe", { files: ignored_project_files.join(", ") })]),
];

export const environmentNotes = ({ replaced_environment }: Pick<ConfiguredAgent, "replaced_environment">): string[] => (replaced_environment.length === 0 ? [] : [t("deskReplacesNames", { names: replaced_environment.join(", ") })]);

export function accountExpiry(agent: ConfiguredAgent): number {
  if (!agent.account && !agent.model_listing) return Infinity;
  return (agent.model_catalog_refreshed_at_ms ?? 0) + 15 * 60_000;
}

export function expireAccount(agent: ConfiguredAgent, now: number): ConfiguredAgent {
  return now < accountExpiry(agent) ? agent : { ...agent, account: null, model_listing: null };
}

export function modelNotes({ family, account, model_listing }: Pick<ConfiguredAgent, "family" | "account" | "model_listing">): string[] {
  if (family === "opencode") return [t("modelRunsOnThisMachineNo")];
  const state = account && {
    signed_in: t("signedIn"),
    signed_out: t("notSignedIn"),
    timeout: t("accountCheckTimedOut"),
    invalid_response: t("invalidAccountResponse"),
    unavailable: t("accountUnknown"),
  }[account.state];
  const plan = account?.state === "signed_in" && account.plan ? account.plan.charAt(0).toUpperCase() + account.plan.slice(1) : null;
  const listing = model_listing && (model_listing === "listed" ? t("inTheCatalog") : t("notInTheCatalog"));
  const note = [state, plan, listing].filter(Boolean).join(" · ");
  return note ? [note] : [];
}

export const PERMISSIONS: { value: Permission; label: string }[] = [
  { value: "ask", get label() { return t("askEveryTime"); } },
  { value: "auto", get label() { return t("autoApproveSafeActions"); } },
  { value: "full_access", get label() { return t("fullAccess"); } },
];

export const permissionLabel = (permission: Permission): string => PERMISSIONS.find(({ value }) => value === permission)!.label;
