import { useState } from "react";
import type { InterfaceStore } from "../interfaceStore";
import { terminalToCentre, terminalToPanel } from "../workspaceState";
import { START_DOCK, isDockLayout, unfolded } from "./TerminalDock";
import { useInterface } from "./useInterface";
import type { ChangeWorkspace, useTerminals } from "./useTerminals";

interface DockInput {
  store: InterfaceStore;
  panel: ReturnType<ReturnType<typeof useTerminals>["at"]>;
  place: string;
  agents: number;
  canOpen: boolean;
  isShown: boolean;
  update: ChangeWorkspace;
  onShow: () => void;
}

export function useBottomDock({ store, panel, place, agents, canOpen, isShown, update, onShow }: DockInput) {
  const [layout, setLayout] = useInterface(store, "terminal-dock", START_DOCK, isDockLayout);
  const [output, setOutput] = useState<number>();
  const [focusTurn, setFocusTurn] = useState(0);
  const current = panel.tabs.current;

  const focus = () => {
    onShow();
    setLayout(unfolded);
    setFocusTurn((turn) => turn + 1);
  };
  const open = () => {
    setOutput(undefined);
    panel.open();
    focus();
  };
  const toggle = () => {
    if (isShown && (layout.view === "open" || layout.view === "maximized")) return setLayout({ ...layout, view: panel.tabs.tabs.length + agents > 0 ? "folded" : "hidden" });
    return panel.tabs.tabs.length === 0 && canOpen ? open() : focus();
  };
  const raise = (tab = current) => tab && update((state) => terminalToCentre(state, place, tab));
  const lower = (terminal: string) => {
    update((state) => terminalToPanel(state, terminal));
    setOutput(undefined);
    setLayout(unfolded);
  };
  return { layout, setLayout, output, setOutput, focusTurn, hasTerminal: !!current, open, toggle, raise, lower };
}
