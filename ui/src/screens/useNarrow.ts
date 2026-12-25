import { useSyncExternalStore } from "react";

const narrow = matchMedia("(max-width: 764px)");
const watch = (changed: () => void) => {
  narrow.addEventListener("change", changed);
  return () => narrow.removeEventListener("change", changed);
};

export const useNarrow = (): boolean => useSyncExternalStore(watch, () => narrow.matches);
