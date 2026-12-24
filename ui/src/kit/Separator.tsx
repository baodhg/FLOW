import type { KeyboardEvent } from "react";
import { useDrag } from "./useDrag";

interface SeparatorProps {
  label: string;
  orientation?: "vertical" | "horizontal";
  value: number;
  min: number;
  max: number;
  onDrag: (clientX: number, clientY: number) => void;
  onStep: (direction: -1 | 1) => void;
  onReset: () => void;
}

export function Separator({ label, orientation = "vertical", value, min, max, onDrag, onStep, onReset }: SeparatorProps) {
  const startDrag = useDrag({ onMove: onDrag });
  const onKeyDown = (event: KeyboardEvent) => {
    const [back, forward] = orientation === "vertical" ? ["ArrowLeft", "ArrowRight"] : ["ArrowUp", "ArrowDown"];
    if (event.key !== back && event.key !== forward) return;
    event.preventDefault();
    onStep(event.key === back ? -1 : 1);
  };
  return (
    <div
      className="fl-separator"
      role="separator"
      aria-orientation={orientation}
      aria-label={label}
      aria-valuemin={Math.round(min)}
      aria-valuemax={Math.round(max)}
      aria-valuenow={Math.round(value)}
      tabIndex={0}
      onPointerDown={startDrag}
      onDoubleClick={onReset}
      onKeyDown={onKeyDown}
    />
  );
}
