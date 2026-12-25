import { useEffect, useReducer, useRef } from "react";
import type { CSSProperties, KeyboardEvent, ReactNode } from "react";
import type { OpenedFolder } from "../core";
import { Button, CloseIcon, FolderIcon, IconButton, PlusIcon, Separator, SplitDownIcon, SplitRightIcon, StatusIcon, classes } from "../kit";
import { currentTab, panesOf } from "../terminalLayout";
import type { PaneTree, SplitStep, TerminalTab } from "../terminalLayout";
import { exitText, tabNames } from "../terminalText";
import { TerminalFolderMenu } from "./TerminalFolderMenu";
import { TerminalOmitted } from "./TerminalOmitted";
import { TerminalPane } from "./TerminalPane";
import type { SessionState, TerminalSession } from "./terminalSession";
import type { Terminals } from "./useTerminals";
import "./terminal.css";

const RATIO_STEP = 0.04;

interface TerminalPanelProps {
  terminals: Terminals;
  folder: OpenedFolder | undefined;
  isFolded?: boolean;
  actions?: ReactNode;
  onUse?: () => void;
  onOpenFolder: () => void;
}

export function TerminalPanel({ terminals, folder, isFolded = false, actions, onUse, onOpenFolder }: TerminalPanelProps) {
  const { tabs, active } = terminals;
  const tab = currentTab(tabs);
  const states = useSessionStates(terminals);
  const names = tabNames(tabs.tabs.map((item) => states(item.active)?.process ?? ""));

  useEffect(() => {
    if (!isFolded && active !== undefined) terminals.session(active)?.focus();
  }, [active, isFolded]);

  const use = (action: () => void) => () => {
    action();
    onUse?.();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (!event.metaKey || event.ctrlKey || event.altKey) return;
    const key = event.key.toLowerCase();
    const action =
      key === "t" && !event.shiftKey
        ? use(() => terminals.open())
        : key === "d"
          ? use(() => terminals.split(event.shiftKey ? "column" : "row"))
          : key === "w" && tab
            ? () => (event.shiftKey ? terminals.closeTab(tab.id) : terminals.close(tab.active))
            : undefined;
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    action();
  };

  return (
    <div className="fl-card terminal-panel" data-folded={isFolded || undefined} onKeyDownCapture={onKeyDown}>
      <header className="terminal-bar">
        <div className="terminal-tabs" role="tablist" aria-label="Các terminal">
          {tabs.tabs.map((item, index) => (
            <PanelTab
              key={item.id}
              tab={item}
              name={names[index]!}
              isCurrent={item === tab}
              session={terminals.session(item.active)}
              onSelect={use(() => terminals.select(item.active))}
              onClose={() => terminals.closeTab(item.id)}
            />
          ))}
        </div>
        <TerminalFolderMenu folder={folder} current={terminals.nearby()} onPick={(path) => use(() => terminals.open(path))()} />
        <div className="terminal-actions">
          {tab && <TerminalOmitted states={panesOf(tab.tree).map(states)} />}
          <IconButton label="Chia ngang" shortcut="⌘D" disabled={!folder || !tab} onClick={use(() => terminals.split("row"))}>
            <SplitRightIcon />
          </IconButton>
          <IconButton label="Chia dọc" shortcut="⇧⌘D" disabled={!folder || !tab} onClick={use(() => terminals.split("column"))}>
            <SplitDownIcon />
          </IconButton>
          {actions}
        </div>
      </header>
      <div className="terminal-body">
        {tab ? (
          <PaneTreeView key={tab.id} tree={tab.tree} path={[]} tab={tab} terminals={terminals} />
        ) : (
          <div className="terminal-empty">
            {folder ? (
              <Button icon={<PlusIcon />} onClick={use(() => terminals.open())}>
                Terminal mới
              </Button>
            ) : (
              <Button icon={<FolderIcon />} onClick={onOpenFolder}>
                Mở thư mục
              </Button>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

function useSessionStates(terminals: Terminals): (pane: string) => SessionState | undefined {
  const [, refresh] = useReducer((count: number) => count + 1, 0);
  useEffect(() => {
    const stops = terminals.tabs.tabs.flatMap((tab) => panesOf(tab.tree)).map((pane) => terminals.session(pane)?.watch(refresh));
    return () => stops.forEach((stop) => stop?.());
  }, [terminals.tabs]);
  return (pane) => terminals.session(pane)?.snapshot();
}

interface PanelTabProps {
  tab: TerminalTab;
  name: string;
  isCurrent: boolean;
  session: TerminalSession | undefined;
  onSelect: () => void;
  onClose: () => void;
}

function PanelTab({ tab, name, isCurrent, session, onSelect, onClose }: PanelTabProps) {
  const state = session?.snapshot();
  const count = panesOf(tab.tree).length;
  const hasExited = state?.status === "exited";
  const ended = hasExited ? exitText(state.code, state.signal) : state?.failure?.error.message;
  return (
    <div className={classes("terminal-tab", isCurrent && "terminal-tab-current")}>
      <button
        type="button"
        role="tab"
        aria-selected={isCurrent}
        aria-label={[name, count > 1 && `${count} ô`, ended].filter(Boolean).join(", ")}
        data-tip={session && [session.place.root, session.place.path].filter(Boolean).join("/")}
        onClick={onSelect}
      >
        {ended && <StatusIcon state={hasExited && state.code === 0 && !state.signal ? "done" : "failed"} />}
        <span>{name}</span>
        {count > 1 && <b className="terminal-count">{count}</b>}
      </button>
      <IconButton label={`Đóng ${name}`} shortcut={isCurrent ? "⇧⌘W" : undefined} onClick={onClose}>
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
          onSelect={() => terminals.select(tree)}
          onStartAgain={() => terminals.reopen(tree)}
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
