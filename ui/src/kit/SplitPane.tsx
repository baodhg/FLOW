import { createContext, useContext, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { clamp, classes } from "./classes";
import { IconButton } from "./Button";
import { FoldIcon, SwapIcon, UnfoldIcon } from "./icons";
import { Separator } from "./Separator";
import type { SplitLayout } from "./types";
import { useDrag } from "./useDrag";

const GAP = 4;
const MIN_PANE = 240;
const STEP = 0.04;
const SWAP_MS = 350;

export const DEFAULT_SPLIT_LAYOUT: SplitLayout = { ratio: 0.5, flipped: false };

function minLeftShare(width: number): number {
  const room = width - GAP;
  return room > 0 ? Math.min(0.45, MIN_PANE / room) : 0.2;
}

type Side = "primary" | "secondary";

interface SplitContextValue {
  swap: () => void;
  swapIfPast: (side: Side, clientX: number) => void;
  collapsed: Side | null;
  toggle: (side: Side) => void;
}

const SplitContext = createContext<SplitContextValue | null>(null);
const SideContext = createContext<Side>("primary");

interface SplitPaneProps {
  primary: ReactNode;
  secondary: ReactNode;
  layout: SplitLayout;
  onLayoutChange: (layout: SplitLayout) => void;
  separatorLabel: string;
}

export function SplitPane({ primary, secondary, layout, onLayoutChange, separatorLabel }: SplitPaneProps) {
  const root = useRef<HTMLDivElement>(null);
  const sides = useRef<Record<Side, HTMLDivElement | null>>({ primary: null, secondary: null });
  const before = useRef<{ rects: Record<Side, DOMRect>; focused: Element | null } | null>(null);
  const leftShare = layout.flipped ? 1 - layout.ratio : layout.ratio;

  const [width, setWidth] = useState(0);
  const [collapsed, setCollapsed] = useState<Side | null>(null);
  const minShare = minLeftShare(width);

  useEffect(() => {
    const node = root.current;
    if (!node) return;
    const observer = new ResizeObserver(() => setWidth(node.clientWidth));
    observer.observe(node);
    return () => observer.disconnect();
  }, []);

  const setLeftShare = (share: number) => {
    const min = minLeftShare(root.current?.clientWidth ?? 0);
    const next = clamp(share, min, 1 - min);
    onLayoutChange({ ...layout, ratio: layout.flipped ? 1 - next : next });
  };

  const context = useMemo<SplitContextValue>(() => {
    const swap = () => {
      const { primary: first, secondary: second } = sides.current;
      if (first && second) {
        before.current = {
          rects: { primary: first.getBoundingClientRect(), secondary: second.getBoundingClientRect() },
          focused: root.current?.contains(document.activeElement) ? document.activeElement : null,
        };
      }
      onLayoutChange({ ...layout, flipped: !layout.flipped });
    };
    const swapIfPast = (side: Side, clientX: number) => {
      const first = sides.current.primary?.getBoundingClientRect();
      const second = sides.current.secondary?.getBoundingClientRect();
      if (!first || !second || first.top !== second.top) return;
      const other = side === "primary" ? second : first;
      const middle = other.left + other.width / 2;
      const isLeft = (side === "primary") !== layout.flipped;
      if (isLeft ? clientX > middle : clientX < middle) swap();
    };
    return { swap, swapIfPast, collapsed, toggle: (side) => setCollapsed((current) => current === side ? null : side) };
  }, [layout, onLayoutChange, collapsed]);

  useLayoutEffect(() => {
    const previous = before.current;
    before.current = null;
    if (!previous) return;
    if (previous.focused instanceof HTMLElement) previous.focused.focus({ preventScroll: true });
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    for (const side of ["primary", "secondary"] as const) {
      const node = sides.current[side];
      if (!node) continue;
      const now = node.getBoundingClientRect();
      const from = previous.rects[side];
      node.animate(
        [{ transform: `translate(${from.left - now.left}px, ${from.top - now.top}px)` }, { transform: "none" }],
        { duration: SWAP_MS, easing: "cubic-bezier(0.22, 1, 0.36, 1)" },
      );
    }
  }, [layout.flipped]);

  const pane = (side: Side, content: ReactNode) => (
    <div key={side} className="fl-split-side" data-side={side} aria-hidden={collapsed === side} inert={collapsed === side} ref={(node) => void (sides.current[side] = node)}>
      <SideContext.Provider value={side}>{content}</SideContext.Provider>
    </div>
  );
  const separator = (
    <Separator
      key="separator"
      label={separatorLabel}
      value={leftShare * 100}
      min={minShare * 100}
      max={(1 - minShare) * 100}
      onDrag={(clientX) => {
        const rect = root.current?.getBoundingClientRect();
        if (rect) setLeftShare((clientX - rect.left - GAP / 2) / (rect.width - GAP));
      }}
      onStep={(direction) => setLeftShare(leftShare + direction * STEP)}
      onReset={() => onLayoutChange({ ...layout, ratio: 0.5 })}
    />
  );
  const first = pane("primary", primary);
  const second = pane("secondary", secondary);

  return (
    <SplitContext.Provider value={context}>
      <div
        ref={root}
        className="fl-split"
        data-collapsed={collapsed ?? undefined}
        style={{ "--fl-left": collapsed ? ((collapsed === "primary") !== layout.flipped ? "0fr" : "1fr") : `${leftShare}fr`, "--fl-right": collapsed ? ((collapsed === "secondary") !== layout.flipped ? "0fr" : "1fr") : `${1 - leftShare}fr`, "--fl-split-gap": collapsed ? "0px" : "var(--fl-gap)" } as CSSProperties}
      >
        {layout.flipped ? [second, collapsed ? <div key="separator" /> : separator, first] : [first, collapsed ? <div key="separator" /> : separator, second]}
      </div>
    </SplitContext.Provider>
  );
}

interface PaneProps {
  title: string;
  subtitle?: string;
  isPath?: boolean;
  swapLabel?: string;
  collapseLabel?: string;
  restoreLabel?: string;
  bar?: ReactNode;
  children: ReactNode;
}

export function Pane({ title, subtitle, isPath, swapLabel, collapseLabel, restoreLabel, bar, children }: PaneProps) {
  const split = useContext(SplitContext);
  const side = useContext(SideContext);
  const collapsed = split?.collapsed ?? null;
  const headingId = useId();
  const [lifted, setLifted] = useState(false);
  const startDrag = useDrag({
    onMove: (clientX) => {
      setLifted(true);
      split?.swapIfPast(side, clientX);
    },
    onEnd: () => setLifted(false),
  });
  return (
    <section className={classes("fl-card", "fl-pane", lifted && "fl-pane-lifted")} aria-labelledby={headingId}>
      <header className={classes("fl-pane-header", split !== null && "fl-pane-movable")} onPointerDown={split ? startDrag : undefined}>
        <div className={classes(bar !== undefined && "fl-hidden")}>
          <h2 id={headingId} className={classes(isPath && "fl-mono")} data-tip-overflow={isPath ? "" : undefined}>
            {title}
          </h2>
          {subtitle && <p>{subtitle}</p>}
        </div>
        {bar}
        {split && swapLabel && (
          <IconButton label={swapLabel} onClick={split.swap}>
            <SwapIcon />
          </IconButton>
        )}
        {split && collapseLabel && collapsed === null && <IconButton label={collapseLabel} onClick={() => split.toggle(side)}><FoldIcon /></IconButton>}
        {split && restoreLabel && collapsed !== null && collapsed !== side && <IconButton label={restoreLabel} onClick={() => split.toggle(collapsed)}><UnfoldIcon /></IconButton>}
      </header>
      {children}
    </section>
  );
}
