import { useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";

interface SegmentedControlProps<T extends string> {
  label: string;
  options: { value: T; label: string; icon?: ReactNode }[];
  value: T;
  onChange: (value: T) => void;
  iconsOnly?: boolean;
}

export function SegmentedControl<T extends string>({ label, options, value, onChange, iconsOnly = false }: SegmentedControlProps<T>) {
  const root = useRef<HTMLDivElement>(null);
  const [thumb, setThumb] = useState<{ left: number; width: number } | null>(null);

  useLayoutEffect(() => {
    const node = root.current;
    if (!node) return;
    const measure = () => {
      const pressed = node.querySelector<HTMLElement>('[aria-pressed="true"]');
      setThumb(pressed ? { left: pressed.offsetLeft, width: pressed.offsetWidth } : null);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    for (const child of node.querySelectorAll("button")) observer.observe(child);
    return () => observer.disconnect();
  }, [value, options.length]);

  return (
    <div ref={root} className="fl-segments" role="group" aria-label={label}>
      {thumb && <i className="fl-segments-thumb" style={{ width: thumb.width, transform: `translateX(${thumb.left}px)` }} />}
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          aria-pressed={option.value === value}
          aria-label={iconsOnly ? option.label : undefined}
          onClick={() => onChange(option.value)}
        >
          {option.icon}
          {!iconsOnly && option.label}
        </button>
      ))}
    </div>
  );
}
