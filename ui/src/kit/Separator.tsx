import type { KeyboardEvent } from "react";
import { useDrag } from "./useDrag";

interface SeparatorProps {
  label: string;
  value: number;
  min: number;
  max: number;
  onDrag: (clientX: number) => void;
  onStep: (direction: -1 | 1) => void;
  onReset: () => void;
}

export function Separator({ label, value, min, max, onDrag, onStep, onReset }: SeparatorProps) {
  const startDrag = useDrag({ onMove: onDrag });
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    onStep(event.key === "ArrowLeft" ? -1 : 1);
  };
  return (
    <div
      className="fl-separator"
      role="separator"
      aria-orientation="vertical"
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
