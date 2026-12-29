import { useSyncExternalStore } from "react";
import { en } from "./locales/en.ts";
import { vi } from "./locales/vi.ts";

export type Language = "en" | "vi";
export type Message = keyof typeof en;
type Label = { [Key in Message]: [Names<(typeof en)[Key]>] extends [never] ? Key : never }[Message];

type Names<Text extends string> = Text extends `${string}{${infer Slot}}${infer Rest}` ? (Slot extends `${infer Name}:${string}` ? Name : Slot) | Names<Rest> : never;
type Values<Key extends Message> = { [Name in Names<(typeof en)[Key]>]: string | number };
type Input<Key extends Message> = [Names<(typeof en)[Key]>] extends [never] ? [] : [values: Values<Key>];

export const LANGUAGES: { value: Language; label: string }[] = [
  { value: "en", label: "English" },
  { value: "vi", label: "Tiếng Việt" },
];
const MESSAGES: Record<Language, Record<Message, string>> = { en, vi };
const LOCALES: Record<Language, string> = { en: "en-US", vi: "vi-VN" };
const SLOT = /\{(\w+)(?::([^|}]*)\|([^}]*))?\}/g;

let current: Language = "en";
const watchers = new Set<() => void>();
const watch = (notify: () => void) => {
  watchers.add(notify);
  return () => void watchers.delete(notify);
};

export const isLanguage = (value: unknown): value is Language => LANGUAGES.some((language) => language.value === value);
export const currentLanguage = () => current;
export const currentLocale = () => LOCALES[current];
export const useLanguage = () => useSyncExternalStore(watch, currentLanguage, currentLanguage);

export function setLanguage(language: Language): void {
  if (language === current) return;
  current = language;
  for (const notify of watchers) notify();
}

export function showLanguage(wanted: unknown): void {
  const language = isLanguage(wanted) ? wanted : "en";
  document.documentElement.lang = language;
  setLanguage(language);
}

export function inEveryLanguage<T>(read: () => T): T[] {
  const chosen = current;
  try {
    return LANGUAGES.map(({ value }) => {
      current = value;
      return read();
    });
  } finally {
    current = chosen;
  }
}

export function t<Key extends Message>(key: Key, ...[values]: Input<Key>): string {
  const known = values as Record<string, string | number> | undefined;
  return MESSAGES[current][key].replace(SLOT, (_slot, name: string, one?: string, many?: string) => {
    const value = String(known![name]);
    if (one === undefined) return value;
    return value === "1" ? one : many!;
  });
}

export function labels<Name extends string>(keys: Record<Name, Label>): Record<Name, string> {
  const shown = {} as Record<Name, string>;
  for (const name of Object.keys(keys) as Name[]) Object.defineProperty(shown, name, { enumerable: true, get: () => MESSAGES[current][keys[name]] });
  return shown;
}
