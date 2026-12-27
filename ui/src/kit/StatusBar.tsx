import { useEffect, useId, useRef, useState } from "react";
import type { ReactNode } from "react";

export interface StatusSegment {
  id: string;
  icon: ReactNode;
  label: string;
  value: string;
  align?: "end";
  details: ReactNode;
}

export function StatusBar({ label, segments, children }: { label: string; segments: StatusSegment[]; children?: ReactNode }) {
  const [open, setOpen] = useState<string | null>(null);
  const root = useRef<HTMLElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const id = useId();
  const isShown = segments.some((segment) => segment.id === open);

  useEffect(() => {
    const bar = root.current;
    const host = bar?.closest<HTMLElement>(".fl-root");
    if (!bar || !host) return;
    const observer = new ResizeObserver(() => {
      host.style.setProperty("--fl-status-height", `${bar.offsetHeight}px`);
    });
    observer.observe(bar, { box: "border-box" });
    return () => {
      observer.disconnect();
      host.style.removeProperty("--fl-status-height");
    };
  }, []);

  useEffect(() => {
    if (!isShown) return;
    panel.current?.focus();
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Element;
      if (!panel.current?.contains(target) && !target.closest(".fl-status-segment")) setOpen(null);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      root.current?.querySelector<HTMLElement>(`[data-segment="${open}"]`)?.focus();
      setOpen(null);
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open, isShown]);

  const draw = (segment: StatusSegment) => {
    const isOpen = open === segment.id;
    return (
      <div key={segment.id} className="fl-status-slot">
        <button
          type="button"
          className="fl-status-segment"
          data-segment={segment.id}
          aria-haspopup="dialog"
          aria-expanded={isOpen}
          aria-controls={isOpen ? `${id}-${segment.id}` : undefined}
          onClick={() => setOpen(isOpen ? null : segment.id)}
        >
          {segment.icon}
          <span>{segment.label}</span>
          <b>{segment.value}</b>
        </button>
        {isOpen && (
          <div
            ref={panel}
            id={`${id}-${segment.id}`}
            className="fl-status-panel"
            data-align={segment.align}
            role="dialog"
            aria-label={segment.label}
            tabIndex={-1}
            onClick={(event) => (event.target as Element).closest("button") && setOpen(null)}
          >
            {segment.details}
          </div>
        )}
      </div>
    );
  };

  return (
    <footer ref={root} className="fl-status-bar" aria-label={label}>
      {segments.filter((segment) => !segment.align).map(draw)}
      <i className="fl-status-gap" />
      {segments.filter((segment) => segment.align).map(draw)}
      {children}
    </footer>
  );
}

export function StatusFacts({ rows }: { rows: [string, string][] }) {
  return (
    <dl className="fl-status-facts">
      {rows.map(([name, value]) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
