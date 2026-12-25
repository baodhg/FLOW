import { useCallback, useMemo, useSyncExternalStore } from "react";
import type { InterfaceStore } from "../interfaceStore";

export type Update<T> = (change: T | ((current: T) => T)) => void;

export function useInterface<T extends object | string | number>(store: InterfaceStore, name: string, initial: T, isValid: (value: unknown) => value is T): [T, Update<T>] {
  useSyncExternalStore(store.watch, store.snapshot);
  const saved = store.raw(name);
  const value = useMemo(() => (isValid(saved) ? saved : initial), [saved]);
  const update = useCallback(
    (change: T | ((current: T) => T)) => {
      const current = store.value(name, initial, isValid);
      const next = typeof change === "function" ? change(current) : change;
      if (next !== current) store.change(name, next, initial);
    },
    [store, name],
  );
  return [value, update];
}
