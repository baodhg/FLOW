import { useCallback, useState } from "react";

export function usePersistentState<T>(
  key: string,
  initial: T,
  isValid: (value: unknown) => value is T,
): [T, (next: T) => void] {
  const [state, setState] = useState<T>(() => read(key, isValid) ?? initial);
  const update = useCallback(
    (next: T) => {
      setState(next);
      try {
        localStorage.setItem(key, JSON.stringify(next));
      } catch (error) {
        console.warn(`cannot save ${key}`, error);
      }
    },
    [key],
  );
  return [state, update];
}

function read<T>(key: string, isValid: (value: unknown) => value is T): T | undefined {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(key) ?? "null");
    return isValid(value) ? value : undefined;
  } catch (error) {
    console.warn(`cannot read ${key}`, error);
    return undefined;
  }
}
