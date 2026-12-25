import { useCallback, useEffect, useRef, useState } from "react";
import type { OpenedFolder } from "../core";
import { failureLine } from "../terminalText";
import { NO_TABS, addTab, closePane, currentTab, panesOf, renamePane, selectPane, setRatio, splitPane } from "../terminalLayout";
import type { SplitDirection, SplitStep, TabSet } from "../terminalLayout";
import { TerminalSession } from "./terminalSession";
import type { SessionPlace } from "./terminalSession";

let lastPane = 0;

export function useTerminals(folder: OpenedFolder | undefined, theme: string, fontSize: number) {
  const [tabs, setTabs] = useState<TabSet>(NO_TABS);
  const sessions = useRef(new Map<string, TerminalSession>());

  const active = currentTab(tabs)?.active;
  const session = (pane: string) => sessions.current.get(pane);

  useEffect(() => {
    for (const open of sessions.current.values()) open.setAppearance(theme, fontSize);
  }, [theme, fontSize, tabs]);

  useEffect(() => {
    const open = sessions.current;
    return () => open.forEach((item) => item.dispose());
  }, []);

  const start = useCallback(
    (place: SessionPlace) => {
      const pane = `terminal-${++lastPane}`;
      sessions.current.set(pane, new TerminalSession(place, fontSize));
      return pane;
    },
    [fontSize],
  );

  const placeAt = (path: string): SessionPlace | undefined => folder && { root: folder.path, path };
  const nearby = (): SessionPlace | undefined => {
    const current = active === undefined ? undefined : session(active)?.place;
    return current && current.root === folder?.path ? current : placeAt("");
  };

  const open = (path?: string) => {
    const place = path === undefined ? nearby() : placeAt(path);
    if (place) setTabs(addTab(tabs, start(place)));
  };
  const split = (direction: SplitDirection) => {
    const place = nearby();
    if (!place) return;
    setTabs(active === undefined ? addTab(tabs, start(place)) : splitPane(tabs, active, direction, start(place)));
  };
  const stop = (pane: string) => {
    session(pane)?.dispose();
    sessions.current.delete(pane);
  };
  const close = (pane: string) => {
    stop(pane);
    setTabs(closePane(tabs, pane));
  };
  const closeTab = (id: string) => {
    const closing = tabs.tabs.find((tab) => tab.id === id);
    if (!closing) return;
    const panes = panesOf(closing.tree);
    panes.forEach(stop);
    setTabs(panes.reduce(closePane, tabs));
  };
  const reopen = (pane: string) => {
    const ended = session(pane);
    if (!ended) return;
    const { place } = ended;
    if (place.root !== folder?.path) return ended.printLast(failureLine("Không mở lại được", [`${place.root} không còn là thư mục đang mở`]));
    const next = start(place);
    stop(pane);
    setTabs(renamePane(tabs, pane, next));
  };

  return {
    tabs,
    active,
    session,
    open,
    split,
    close,
    closeTab,
    reopen,
    nearby,
    select: (pane: string) => setTabs((current) => selectPane(current, pane)),
    resize: (tab: string, path: SplitStep[], ratio: number) => setTabs(setRatio(tabs, tab, path, ratio)),
  };
}

export type Terminals = ReturnType<typeof useTerminals>;
