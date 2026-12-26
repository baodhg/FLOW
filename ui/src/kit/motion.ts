import { useLayoutEffect, useRef } from "react";
import type { RefObject } from "react";
import { animate } from "motion/mini";

export const isMotionReduced = (node: Element) => matchMedia("(prefers-reduced-motion: reduce)").matches || node.closest('[data-motion="reduce"]') !== null;

export function useReorder<T extends HTMLElement>(order: string): RefObject<T | null> {
  const list = useRef<T>(null);
  const places = useRef(new Map<string, number>());
  useLayoutEffect(() => {
    const node = list.current;
    if (!node) return;
    const before = places.current;
    const rows = [...node.querySelectorAll<HTMLElement>("[data-order]")];
    places.current = new Map(rows.map((row) => [row.dataset.order!, row.offsetTop]));
    if (before.size === 0 || isMotionReduced(node)) return;
    const moving = rows.flatMap((row) => {
      const old = before.get(row.dataset.order!);
      if (old === undefined) return [animate(row, { opacity: [0, 1] }, { duration: 0.25 })];
      const distance = old - row.offsetTop;
      return distance === 0 ? [] : [animate(row, { transform: [`translateY(${distance}px)`, "translateY(0px)"] }, { duration: 0.45, ease: [0.22, 1, 0.36, 1] })];
    });
    return () => moving.forEach((one) => one.cancel());
  }, [order]);
  return list;
}
