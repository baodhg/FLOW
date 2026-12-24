import { useEffect } from "react";

export function useStepKeys(step: (delta: number) => void): void {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const isStep = (event.key.toLowerCase() === "g" && (event.metaKey || event.ctrlKey)) || event.key === "F4";
      if (!isStep) return;
      event.preventDefault();
      step(event.shiftKey ? -1 : 1);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
}
