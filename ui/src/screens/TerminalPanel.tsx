import { useEffect, useReducer, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import type { AgentFamily } from "../core";
import { AgentBrandIcon, Button, CloseIcon, IconButton, PlusIcon, SplitDownIcon, SplitRightIcon, StatusIcon, ToCentreIcon, classes } from "../kit";
import { currentTab, panesOf } from "../terminalLayout";
import type { TerminalTab } from "../terminalLayout";
import { byteSize, exitText, tabNames } from "../terminalText";
import { PaneGrid } from "./PaneGrid";
import { TerminalOmitted } from "./TerminalOmitted";
import { TerminalPane } from "./TerminalPane";
import { OutputMirror } from "./OutputMirror";
import type { SessionState, TerminalSession } from "./terminalSession";
import type { Terminals } from "./useTerminals";
import "./terminal.css";

export interface AgentOutput {
  id: number;
  name: string;
  family: AgentFamily | null;
  session: TerminalSession;
}

interface TerminalPanelProps {
  terminals: Terminals;
  canOpen: boolean;
  outputs: AgentOutput[];
  output: number | undefined;
  onOutput: (id: number | undefined) => void;
  onRaise: (tab: string) => void;
  focusTurn: number;
  isFolded?: boolean;
  actions?: ReactNode;
  onUse?: () => void;
  onContext?: (text: string) => void;
}

export function TerminalPanel({ terminals, canOpen, outputs, output, onOutput, onRaise, focusTurn, isFolded = false, actions, onUse, onContext }: TerminalPanelProps) {
  const { tabs, active } = terminals;
  const [problem, setProblem] = useState<string>();
  const shown = outputs.find(({ id }) => id === output);
  const tab = shown ? undefined : currentTab(tabs);
  const states = useSessionStates(terminals);
  const names = tabNames(tabs.tabs.map((item) => states(item.active)?.process ?? ""));

  useEffect(() => {
    if (!isFolded && tab && active !== undefined && document.activeElement?.closest(".terminal-dock")) terminals.session(active)?.focus();
  }, [active, isFolded, shown]);
  useEffect(() => {
    if (focusTurn > 0 && active !== undefined) terminals.session(active)?.focus();
  }, [focusTurn]);

  const use = (action: () => void) => () => {
    onOutput(undefined);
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
          {outputs.map(({ id, name, family }) => (
            <div key={id} className={classes("terminal-tab", "terminal-output-tab", id === output && "terminal-tab-current")}>
              <button
                type="button"
                role="tab"
                aria-selected={id === output}
                aria-label={`Đầu ra ${name}, chỉ đọc`}
                onClick={() => {
                  onOutput(id);
                  onUse?.();
                }}
              >
                <AgentBrandIcon family={family} />
                <span>{name}</span>
              </button>
            </div>
          ))}
        </div>
        <IconButton label="Terminal mới" shortcut="⌘T" disabled={!canOpen} onClick={use(() => terminals.open())}>
          <PlusIcon />
        </IconButton>
        <div className="terminal-actions">
          {onContext && <Button icon={null} onMouseDown={(event) => event.preventDefault()} onClick={() => {
            const text = (shown?.session ?? (active === undefined ? undefined : terminals.session(active)))?.selectedText();
            if (text) { setProblem(undefined); onContext(text); }
            else setProblem("Hãy chọn đoạn đầu ra trong terminal trước khi kèm ngữ cảnh.");
          }}>Kèm đoạn đã chọn</Button>}
          {tab && <TerminalOmitted states={panesOf(tab.tree).map(states)} />}
          {shown && shown.session.forgottenBytes() > 0 && <span className="terminal-forgotten" data-tip="Phần đầu của đầu ra không còn được giữ">−{byteSize(shown.session.forgottenBytes())}</span>}
          <IconButton label="Đưa lên giữa" disabled={!tab} onClick={() => tab && onRaise(tab.id)}>
            <ToCentreIcon />
          </IconButton>
          <IconButton label="Chia ngang" shortcut="⌘D" disabled={!tab} onClick={use(() => terminals.split("row"))}>
            <SplitRightIcon />
          </IconButton>
          <IconButton label="Chia dọc" shortcut="⇧⌘D" disabled={!tab} onClick={use(() => terminals.split("column"))}>
            <SplitDownIcon />
          </IconButton>
          {actions}
        </div>
      </header>
      {problem && <p className="ws-problem" role="alert">{problem}</p>}
      <div className="terminal-body">
        {shown && !isFolded && <OutputMirror key={shown.id} session={shown.session} label={`Đầu ra ${shown.name}`} />}
        {tab && <TerminalPanes tab={tab} terminals={terminals} />}
        {!shown && !tab && (
          <div className="terminal-empty">
            <Button icon={<PlusIcon />} disabled={!canOpen} onClick={use(() => terminals.open())}>
              Terminal mới
            </Button>
          </div>
        )}
      </div>
    </div>
  );
}

export function useSessionStates(terminals: Terminals): (pane: string) => SessionState | undefined {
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

export function TerminalPanes({ tab, terminals }: { tab: TerminalTab; terminals: Terminals }) {
  return (
    <PaneGrid key={tab.id} tree={tab.tree} rowLabel="Độ rộng hai ô" columnLabel="Độ cao hai ô" onResize={(path, ratio) => terminals.resize(tab.id, path, ratio)}>
      {(pane) => {
        const session = terminals.session(pane);
        return (
          session && (
            <TerminalPane
              key={pane}
              session={session}
              isActive={tab.active === pane}
              isAlone={typeof tab.tree === "string"}
              onSelect={() => terminals.select(pane)}
              onStartAgain={() => terminals.reopen(pane)}
            />
          )
        );
      }}
    </PaneGrid>
  );
}
