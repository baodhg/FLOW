import { useRef } from "react";
import type { CSSProperties, ReactNode } from "react";
import { Separator } from "../kit";
import type { PaneTree, SplitStep } from "../terminalLayout";

const RATIO_STEP = 0.04;

interface PaneGridProps {
  tree: PaneTree;
  rowLabel: string;
  columnLabel: string;
  onResize: (path: SplitStep[], ratio: number) => void;
  path?: SplitStep[];
  children: (pane: string) => ReactNode;
}

export function PaneGrid({ tree, path = [], ...rest }: PaneGridProps) {
  const root = useRef<HTMLDivElement>(null);
  const { rowLabel, columnLabel, onResize, children } = rest;
  if (typeof tree === "string") return children(tree);
  const isRow = tree.direction === "row";
  const resize = (ratio: number) => onResize(path, ratio);
  return (
    <div ref={root} className="pane-grid" data-direction={tree.direction} style={{ "--pane-first": `${tree.ratio}fr`, "--pane-second": `${1 - tree.ratio}fr` } as CSSProperties}>
      <PaneGrid tree={tree.first} path={[...path, "first"]} {...rest} />
      <Separator
        label={isRow ? rowLabel : columnLabel}
        orientation={isRow ? "vertical" : "horizontal"}
        value={tree.ratio * 100}
        min={10}
        max={90}
        onDrag={(clientX, clientY) => {
          const rect = root.current?.getBoundingClientRect();
          if (rect) resize(isRow ? (clientX - rect.left) / rect.width : (clientY - rect.top) / rect.height);
        }}
        onStep={(direction) => resize(tree.ratio + direction * RATIO_STEP)}
        onReset={() => resize(0.5)}
      />
      <PaneGrid tree={tree.second} path={[...path, "second"]} {...rest} />
    </div>
  );
}
