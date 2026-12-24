import { useEffect, useRef, useSyncExternalStore } from "react";
import type { CSSProperties, KeyboardEvent } from "react";
import type { OpenedFolder } from "../core";
import { Button, ChevronDownIcon, ChevronUpIcon, CloseIcon, EmptyState, FolderIcon, IconButton, PlusIcon, Separator, SplitDownIcon, SplitRightIcon, StatusIcon, classes, clamp } from "../kit";
import { currentTab, panesOf } from "../terminalLayout";
import type { PaneTree, SplitStep, TerminalTab } from "../terminalLayout";
import { TerminalFolderMenu } from "./TerminalFolderMenu";
import { TerminalPane } from "./TerminalPane";
import type { SessionState, TerminalSession } from "./terminalSession";
import type { Terminals } from "./useTerminals";
import "./terminal.css";

export interface DockLayout {
  height: number;
  view: "hidden" | "folded" | "open";
}

export const START_DOCK: DockLayout = { height: 280, view: "hidden" };
const MIN_HEIGHT = 140;
const MAX_HEIGHT = 900;
const FOLD_BELOW = 90;
const HEIGHT_STEP = 24;
const RATIO_STEP = 0.04;

export const isDockLayout = (value: unknown): value is DockLayout => {
  const layout = value as DockLayout | null;
  return typeof layout?.height === "number" && layout.height >= MIN_HEIGHT && layout.height <= MAX_HEIGHT && ["hidden", "folded", "open"].includes(layout.view);
};

interface TerminalDockProps {
  terminals: Terminals;
  folder: OpenedFolder | undefined;
  layout: DockLayout;
  onLayout: (layout: DockLayout) => void;
  onOpenFolder: () => void;
}

export function TerminalDock({ terminals, folder, layout, onLayout, onOpenFolder }: TerminalDockProps) {
  const root = useRef<HTMLElement>(null);
  const { tabs, active } = terminals;
  const isFolded = layout.view === "folded";
  const tab = currentTab(tabs);

  useEffect(() => {
    if (!isFolded && active !== undefined) terminals.session(active)?.focus();
  }, [active, isFolded]);

  const unfold = () => onLayout({ ...layout, view: "open" });
  const toggleFold = () => onLayout({ ...layout, view: isFolded ? "open" : "folded" });
  const run = (action: () => void) => () => {
    action();
    unfold();
  };
  const setHeight = (height: number) =>
    onLayout(height < FOLD_BELOW ? { ...layout, view: "folded" } : { height: clamp(height, MIN_HEIGHT, MAX_HEIGHT), view: "open" });
  const onKeyDown = (event: KeyboardEvent) => {
    if (!event.metaKey || event.ctrlKey || event.altKey) return;
    const key = event.key.toLowerCase();
    const action =
      key === "t" && !event.shiftKey
        ? run(() => terminals.open())
        : key === "d"
          ? run(() => terminals.split(event.shiftKey ? "column" : "row"))
          : key === "w" && !event.shiftKey && active !== undefined
            ? () => terminals.close(active)
            : undefined;
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    action();
  };

  return (
    <section
      ref={root}
      className="terminal-dock"
      data-folded={isFolded || undefined}
      aria-label="Terminal"
      style={{ "--terminal-height": `${layout.height}px` } as CSSProperties}
      onKeyDownCapture={onKeyDown}
    >
      <Separator
        label="Độ cao khung Terminal"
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
      <div className="fl-card terminal-card">
        <header className="terminal-bar">
          <div className="terminal-tabs" role="tablist" aria-label="Các terminal">
            {tabs.tabs.map((item) => (
              <DockTab key={item.id} tab={item} isCurrent={item === tab} terminals={terminals} onSelect={run(() => terminals.select(item.active))} />
            ))}
          </div>
          <div className="terminal-new">
            <IconButton label="Thêm terminal" shortcut="⌘T" disabled={!folder} onClick={run(() => terminals.open())}>
              <PlusIcon />
            </IconButton>
            <TerminalFolderMenu folder={folder} onPick={(path) => run(() => terminals.open(path))()} />
          </div>
          <div className="terminal-actions">
            <IconButton label="Chia ngang" shortcut="⌘D" disabled={!folder || !tab} onClick={run(() => terminals.split("row"))}>
              <SplitRightIcon />
            </IconButton>
            <IconButton label="Chia dọc" shortcut="⇧⌘D" disabled={!folder || !tab} onClick={run(() => terminals.split("column"))}>
              <SplitDownIcon />
            </IconButton>
            <IconButton label={isFolded ? "Mở khung Terminal" : "Gập khung Terminal"} shortcut="⌃`" aria-expanded={!isFolded} onClick={toggleFold}>
              {isFolded ? <ChevronUpIcon /> : <ChevronDownIcon />}
            </IconButton>
            {tabs.tabs.length === 0 && (
              <IconButton label="Ẩn khung Terminal" onClick={() => onLayout({ ...layout, view: "hidden" })}>
                <CloseIcon />
              </IconButton>
            )}
          </div>
        </header>
        <div className="terminal-body">
          {tab ? (
            <PaneTreeView key={tab.id} tree={tab.tree} path={[]} tab={tab} terminals={terminals} />
          ) : (
            <div className="terminal-empty">
              <EmptyState title={folder ? "Chưa có terminal nào" : "Chưa mở thư mục nào"}>
                {folder ? `Terminal chạy shell của bạn trong ${folder.name}. Đóng Desk thì mọi tiến trình trong đó dừng theo.` : "Terminal chạy trong thư mục đang mở. Chọn thư mục trước."}
              </EmptyState>
              {folder ? (
                <Button icon={<PlusIcon />} variant="primary" onClick={run(() => terminals.open())}>
                  Mở terminal
                </Button>
              ) : (
                <Button icon={<FolderIcon />} variant="primary" onClick={onOpenFolder}>
                  Mở thư mục
                </Button>
              )}
            </div>
          )}
        </div>
      </div>
    </section>
  );
}

const IDLE = () => () => undefined;

function useSessionState(session: TerminalSession | undefined): SessionState | undefined {
  return useSyncExternalStore(session?.watch ?? IDLE, () => session?.snapshot());
}

function DockTab({ tab, isCurrent, terminals, onSelect }: { tab: TerminalTab; isCurrent: boolean; terminals: Terminals; onSelect: () => void }) {
  const session = terminals.session(tab.active);
  const state = useSessionState(session);
  const count = panesOf(tab.tree).length;
  const label = session?.place.label ?? "";
  const ended = state?.status === "exited" ? `đã thoát, mã ${state.code ?? "không rõ"}` : state?.status === "failed" ? "có lỗi" : undefined;
  return (
    <div className={classes("terminal-tab", isCurrent && "terminal-tab-current")}>
      <button type="button" role="tab" aria-selected={isCurrent} aria-label={[label, count > 1 && `${count} ô`, ended].filter(Boolean).join(", ")} onClick={onSelect}>
        {ended && <StatusIcon state={state?.status === "exited" && state.code === 0 ? "done" : "failed"} />}
        <span data-tip-overflow="">{label}</span>
        {count > 1 && <b className="terminal-count">{count}</b>}
      </button>
      <IconButton label={`Đóng ${label}`} onClick={() => terminals.closeTab(tab.id)}>
        <CloseIcon />
      </IconButton>
    </div>
  );
}

function PaneTreeView({ tree, path, tab, terminals }: { tree: PaneTree; path: SplitStep[]; tab: TerminalTab; terminals: Terminals }) {
  const root = useRef<HTMLDivElement>(null);
  if (typeof tree === "string") {
    const session = terminals.session(tree);
    return (
      session && (
        <TerminalPane
          key={tree}
          session={session}
          isActive={tab.active === tree}
          isAlone={typeof tab.tree === "string"}
          canReopen={terminals.canReopen(tree)}
          onSelect={() => terminals.select(tree)}
          onClose={() => terminals.close(tree)}
          onReopen={() => terminals.reopen(tree)}
        />
      )
    );
  }
  const isRow = tree.direction === "row";
  const resize = (ratio: number) => terminals.resize(tab.id, path, ratio);
  return (
    <div
      ref={root}
      className="terminal-split"
      data-direction={tree.direction}
      style={{ "--terminal-first": `${tree.ratio}fr`, "--terminal-second": `${1 - tree.ratio}fr` } as CSSProperties}
    >
      <PaneTreeView tree={tree.first} path={[...path, "first"]} tab={tab} terminals={terminals} />
      <Separator
        label={isRow ? "Độ rộng hai ô" : "Độ cao hai ô"}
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
      <PaneTreeView tree={tree.second} path={[...path, "second"]} tab={tab} terminals={terminals} />
    </div>
  );
}
