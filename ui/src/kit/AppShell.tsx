import { useEffect, useRef } from "react";
import type { CSSProperties, ReactNode } from "react";
import { clamp } from "./classes";
import { Separator } from "./Separator";
import type { ShellLayout } from "./types";

const MIN_WIDTH = 150;
const MAX_WIDTH = 300;
const COLLAPSED_WIDTH = 52;
const COLLAPSE_BELOW = 120;
const STEP = 16;

export const DEFAULT_SHELL_LAYOUT: ShellLayout = { width: 184, collapsed: false };

interface AppShellProps {
  sidebar: ReactNode;
  children: ReactNode;
  layout: ShellLayout;
  onLayoutChange: (layout: ShellLayout) => void;
  separatorLabel: string;
}

export function AppShell({ sidebar, children, layout, onLayoutChange, separatorLabel }: AppShellProps) {
  const root = useRef<HTMLDivElement>(null);
  const width = layout.collapsed ? COLLAPSED_WIDTH : layout.width;

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey || event.key.toLowerCase() !== "b") return;
      if (!root.current?.checkVisibility()) return;
      event.preventDefault();
      onLayoutChange({ ...layout, collapsed: !layout.collapsed });
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [layout, onLayoutChange]);

  const onDrag = (clientX: number) => {
    const left = root.current?.getBoundingClientRect().left ?? 0;
    const next = clientX - left;
    onLayoutChange(
      next < COLLAPSE_BELOW
        ? { ...layout, collapsed: true }
        : { width: clamp(next, MIN_WIDTH, MAX_WIDTH), collapsed: false },
    );
  };
  const onStep = (direction: -1 | 1) => {
    if (layout.collapsed) {
      if (direction === 1) onLayoutChange({ ...layout, collapsed: false });
      return;
    }
    const next = layout.width + direction * STEP;
    onLayoutChange(next < MIN_WIDTH ? { ...layout, collapsed: true } : { ...layout, width: Math.min(next, MAX_WIDTH) });
  };

  return (
    <div className="fl-shell-frame">
      <div
        ref={root}
        className="fl-shell"
        data-collapsed={layout.collapsed || undefined}
        style={{ "--fl-sidebar": `${width}px` } as CSSProperties}
      >
        {sidebar}
        <Separator
          label={separatorLabel}
          value={width}
          min={COLLAPSED_WIDTH}
          max={MAX_WIDTH}
          onDrag={onDrag}
          onStep={onStep}
          onReset={() => onLayoutChange(DEFAULT_SHELL_LAYOUT)}
        />
        <div className="fl-shell-main">{children}</div>
      </div>
    </div>
  );
}
