import { useRef } from "react";
import type { CSSProperties, KeyboardEvent } from "react";
import { ChevronDownIcon, ChevronUpIcon, IconButton, MaximizeIcon, RestoreIcon, Separator, clamp } from "../kit";
import { currentTab } from "../terminalLayout";
import { TerminalPanel } from "./TerminalPanel";
import type { AgentOutput } from "./TerminalPanel";
import type { Terminals } from "./useTerminals";
import { t } from "../language";
import "./terminal.css";

export interface DockLayout {
  height: number;
  view: "hidden" | "folded" | "open" | "maximized";
}

export const START_DOCK: DockLayout = { height: 280, view: "hidden" };
const MIN_HEIGHT = 140;
const MAX_HEIGHT = 900;
const FOLD_BELOW = 90;
const HEIGHT_STEP = 24;

export const isDockLayout = (value: unknown): value is DockLayout => {
  const layout = value as DockLayout | null;
  return typeof layout?.height === "number" && layout.height >= MIN_HEIGHT && layout.height <= MAX_HEIGHT && ["hidden", "folded", "open", "maximized"].includes(layout.view);
};

export const unfolded = (layout: DockLayout): DockLayout => (layout.view === "maximized" ? layout : { ...layout, view: "open" });

interface TerminalDockProps {
  terminals: Terminals;
  canOpen: boolean;
  outputs: AgentOutput[];
  output: number | undefined;
  onOutput: (id: number | undefined) => void;
  onRaise: (tab: string) => void;
  focusTurn: number;
  layout: DockLayout;
  onLayout: (layout: DockLayout) => void;
  onContext?: (text: string) => void;
}

export function TerminalDock({ terminals, layout, onLayout, output, ...panel }: TerminalDockProps) {
  const root = useRef<HTMLElement>(null);
  const isFolded = layout.view === "folded";
  const tab = currentTab(terminals.tabs);
  const hasContent = tab !== undefined || panel.outputs.length > 0;
  const isMaximized = layout.view === "maximized" && hasContent;
  const unfold = () => onLayout(unfolded(layout));
  const toggleFold = () => onLayout({ ...layout, view: isFolded ? "open" : hasContent ? "folded" : "hidden" });
  const toggleMaximized = () => onLayout({ ...layout, view: isMaximized ? "open" : "maximized" });
  const setHeight = (height: number) =>
    onLayout(height < FOLD_BELOW ? { ...layout, view: "folded" } : { height: clamp(height, MIN_HEIGHT, MAX_HEIGHT), view: "open" });
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || !event.metaKey || !event.shiftKey || event.ctrlKey || event.altKey || !hasContent) return;
    event.preventDefault();
    event.stopPropagation();
    toggleMaximized();
  };

  return (
    <section
      ref={root}
      className="terminal-dock"
      data-folded={isFolded || undefined}
      data-maximized={isMaximized || undefined}
      aria-label="Terminal"
      style={{ "--terminal-height": `${layout.height}px` } as CSSProperties}
      onKeyDownCapture={onKeyDown}
    >
      <Separator
        label={t("terminalPanelHeight")}
        orientation="horizontal"
        value={isFolded ? 0 : layout.height}
        min={0}
        max={MAX_HEIGHT}
        onDrag={(_, clientY) => {
          const bottom = root.current?.getBoundingClientRect().bottom;
          if (bottom !== undefined) setHeight(bottom - clientY);
        }}
        onStep={(direction) => (isFolded ? direction === -1 && unfold() : setHeight(layout.height - direction * HEIGHT_STEP))}
        onReset={() => onLayout({ height: START_DOCK.height, view: "open" })}
      />
      <TerminalPanel
        terminals={terminals}
        output={output}
        {...panel}
        isFolded={isFolded}
        onUse={unfold}
        actions={
          <>
            <IconButton label={isMaximized ? t("restoreSize") : t("maximize")} shortcut="⇧⌘↩" disabled={!hasContent} onClick={toggleMaximized}>
              {isMaximized ? <RestoreIcon /> : <MaximizeIcon />}
            </IconButton>
            <IconButton label={isFolded ? t("open") : t("collapseTerminalDock")} shortcut="⌃`" aria-expanded={!isFolded} onClick={toggleFold}>
              {isFolded ? <ChevronUpIcon /> : <ChevronDownIcon />}
            </IconButton>
          </>
        }
      />
    </section>
  );
}
