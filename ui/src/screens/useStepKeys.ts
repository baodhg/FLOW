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

export const isStepKey = ({ key, metaKey, ctrlKey, shiftKey }: Pick<KeyboardEvent, "key" | "metaKey" | "ctrlKey" | "shiftKey">) =>
  key === "F4" || (key.toLowerCase() === "g" && (metaKey || (ctrlKey && !shiftKey)));

export const isGitKey = ({ code, metaKey, ctrlKey, shiftKey, altKey }: Pick<KeyboardEvent, "code" | "metaKey" | "ctrlKey" | "shiftKey" | "altKey">) => ctrlKey && shiftKey && !metaKey && !altKey && code === "KeyG";

function onKey(event: KeyboardEvent) {
  const listener = [...byRecentUse].reverse().find(({ root }) => root.checkVisibility());
  if (!isStepKey(event) || !listener) return;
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

export interface BlockPlace {
  position: number;
  blocks: number;
  setPosition: (position: number) => void;
  landing: { current: "first" | "last" };
  move: (delta: number) => boolean;
}

export const blockStep = ({ position, blocks, setPosition, landing, move }: BlockPlace) => (delta: number) => {
  const next = Math.min(position, blocks - 1) + delta;
  if (next >= 0 && next < blocks) return setPosition(next);
  landing.current = delta < 0 ? "last" : "first";
  if (!move(delta)) landing.current = "first";
};
