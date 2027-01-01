import { useRef } from "react";
import type { CSSProperties, ReactNode } from "react";
import { Separator, clamp } from "../kit";
import { RenderBoundary } from "./RenderBoundary";
import { RIGHT_PANELS, RightIcons } from "./SideBars";
import type { RightPanel as Panel } from "./SideBars";
import { t } from "../language";

export interface RightLayout {
  panel: Panel;
  width: number;
  isOpen: boolean;
}

export const START_RIGHT: RightLayout = { panel: "changes", width: 300, isOpen: true };
const MIN = 220;
const MAX = 560;
const CLOSE = 140;
const STEP = 16;

export const isRightLayout = (value: unknown): value is RightLayout => {
  const layout = value as RightLayout | null;
  return typeof layout?.width === "number" && layout.width >= MIN && layout.width <= MAX && layout.panel in RIGHT_PANELS && typeof layout.isOpen === "boolean";
};

interface RightPanelProps {
  layout: RightLayout;
  onLayout: (layout: RightLayout) => void;
  place: string;
  comments: number;
  onPick: (panel: Panel) => void;
  lead: ReactNode;
  panel: ReactNode;
  children: ReactNode;
}

export function RightPanel({ layout, onLayout, place, comments, onPick, lead, panel, children }: RightPanelProps) {
  const middle = useRef<HTMLDivElement>(null);
  const { title } = RIGHT_PANELS[layout.panel];
  const resize = (width: number) => onLayout(width < CLOSE ? { ...layout, isOpen: false } : { ...layout, isOpen: true, width: clamp(width, MIN, MAX) });
  const drag = (clientX: number) => {
    const edge = middle.current?.querySelector(".ws-rail-right")?.getBoundingClientRect().left;
    if (edge !== undefined) resize(edge - clientX);
  };
  return (
    <div ref={middle} className="ws-middle" data-right={layout.isOpen || undefined} style={{ "--ws-right": `${layout.width}px` } as CSSProperties}>
      {children}
      {layout.isOpen && (
        <>
          <Separator label={t("rightPanelWidth")} value={layout.width} min={MIN} max={MAX} onDrag={drag} onStep={(direction) => resize(clamp(layout.width - direction * STEP, MIN, MAX))} onReset={() => onLayout({ ...layout, width: START_RIGHT.width })} />
          <aside className="ws-right" aria-label={title}>
            {panel ? (
              <RenderBoundary resetKey={`${layout.panel}:${place}`} area={title}>
                {panel}
              </RenderBoundary>
            ) : (
              <div className="fl-card" />
            )}
          </aside>
        </>
      )}
      <RightIcons shown={layout.isOpen ? layout.panel : undefined} comments={comments} onPick={onPick} lead={lead} />
    </div>
  );
}
