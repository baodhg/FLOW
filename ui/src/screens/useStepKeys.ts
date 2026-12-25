import { useEffect, useRef } from "react";
import type { RefObject } from "react";

interface Listener {
  root: HTMLElement;
  step: (delta: number) => void;
}

const byRecentUse: Listener[] = [];

function onUse(event: Event) {
  const used = byRecentUse.filter(({ root }) => root.contains(event.target as Node));
  for (const listener of used) byRecentUse.push(...byRecentUse.splice(byRecentUse.indexOf(listener), 1));
}

function onKey(event: KeyboardEvent) {
  const isStep = (event.key.toLowerCase() === "g" && (event.metaKey || event.ctrlKey)) || event.key === "F4";
  const listener = [...byRecentUse].reverse().find(({ root }) => root.checkVisibility());
  if (!isStep || !listener) return;
  event.preventDefault();
  listener.step(event.shiftKey ? -1 : 1);
}

export function useStepKeys(step: (delta: number) => void, root: RefObject<HTMLElement | null>): void {
  const latest = useRef(step);
  latest.current = step;
  useEffect(() => {
    if (!root.current) return;
    const listener: Listener = { root: root.current, step: (delta) => latest.current(delta) };
    if (byRecentUse.push(listener) === 1) {
      window.addEventListener("keydown", onKey);
      window.addEventListener("focusin", onUse);
      window.addEventListener("pointerdown", onUse, true);
    }
    return () => {
      byRecentUse.splice(byRecentUse.indexOf(listener), 1);
      if (byRecentUse.length > 0) return;
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("focusin", onUse);
      window.removeEventListener("pointerdown", onUse, true);
    };
  }, [root]);
}
