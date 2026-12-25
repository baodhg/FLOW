import { useCallback, useEffect, useRef } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";

const DRAG_THRESHOLD = 4;

interface DragHandlers {
  onMove: (clientX: number, clientY: number) => void;
  onEnd?: () => void;
}

export function useDrag(handlers: DragHandlers) {
  const latest = useRef(handlers);
  const stop = useRef<(() => void) | null>(null);
  useEffect(() => {
    latest.current = handlers;
  });
  useEffect(() => () => stop.current?.(), []);

  return useCallback((event: ReactPointerEvent<HTMLElement>) => {
    if (event.button !== 0 || (event.target as Element).closest("button")) return;
    event.preventDefault();
    stop.current?.();
    const { clientX: originX, clientY: originY } = event;
    let moved = false;
    const finish = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", finish);
      window.removeEventListener("pointercancel", finish);
      document.documentElement.classList.remove("fl-dragging");
      stop.current = null;
      latest.current.onEnd?.();
    };
    const move = (next: PointerEvent) => {
      if (next.buttons === 0) return finish();
      moved ||= Math.max(Math.abs(next.clientX - originX), Math.abs(next.clientY - originY)) > DRAG_THRESHOLD;
      if (moved) latest.current.onMove(next.clientX, next.clientY);
    };
    document.documentElement.classList.add("fl-dragging");
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", finish);
    window.addEventListener("pointercancel", finish);
    stop.current = finish;
  }, []);
}
