import { useSyncExternalStore } from "react";

const darkQuery = matchMedia("(prefers-color-scheme: dark)");
const watchDark = (notify: () => void) => {
  darkQuery.addEventListener("change", notify);
  return () => darkQuery.removeEventListener("change", notify);
};

export function useTheme(chosen: unknown): "dark" | "light" {
  const isSystemDark = useSyncExternalStore(watchDark, () => darkQuery.matches);
  if (chosen === "dark" || chosen === "light") return chosen;
  return isSystemDark ? "dark" : "light";
}
