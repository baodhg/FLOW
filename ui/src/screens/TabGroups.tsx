import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent, ReactNode } from "react";
import { CloseIcon, IconButton, SplitDownIcon, SplitRightIcon, classes } from "../kit";
import { useDrag } from "../kit/useDrag";
import type { SplitDirection, SplitStep } from "../terminalLayout";
import { currentOf, isPassing, tabKey } from "../workspaceLayout";
import type { Centre, Side, WorkTab } from "../workspaceLayout";
import { PaneGrid } from "./PaneGrid";
import { RenderBoundary } from "./RenderBoundary";
import { crowdedOf, runsOf } from "../worktreeColors";
import { t } from "../language";

const EDGE_SHARE = 0.25;

export interface TabFace {
  icon: ReactNode;
  name: string;
  detail?: string;
  tip?: string;
  groupedName?: string;
  group?: { key: string; label: string; tip: string; color: number };
}

type Drop = { group: string; at: number } | { group: string; side: Side | "middle" };

interface TabGroupsProps {
  centre: Centre;
  face: (tab: WorkTab) => TabFace;
  body: (tab: WorkTab, isCurrent: boolean) => ReactNode;
  empty: ReactNode;
  onFocusGroup: (group: string) => void;
  onSelect: (tab: WorkTab) => void;
  onPin: (tab: WorkTab) => void;
  onClose: (tab: WorkTab) => void;
  onCloseGroup: (group: string) => void;
  onSplit: (group: string, direction: SplitDirection) => void;
  onMove: (key: string, group: string, index: number) => void;
  onMoveToSide: (key: string, group: string, side: Side) => void;
  onResize: (path: SplitStep[], ratio: number) => void;
  onTabMenu: (event: MouseEvent, tab: WorkTab) => void;
  onRunMenu: (event: MouseEvent, tab: WorkTab, fold: { isFolded: boolean; toggle: () => void }) => void;
}

function dropAt(clientX: number, clientY: number): Drop | undefined {
  const under = document.elementFromPoint(clientX, clientY);
  const root = under?.closest<HTMLElement>("[data-group]");
  const group = root?.dataset.group;
  if (!root || group === undefined) return undefined;
  const tabs = [...root.querySelectorAll<HTMLElement>("[data-tab]")];
  if (under?.closest(".ws-tabbar")) {
    return { group, at: tabs.filter((tab) => tab.getBoundingClientRect().left + tab.offsetWidth / 2 < clientX).length };
  }
  const rect = root.getBoundingClientRect();
  const x = (clientX - rect.left) / rect.width;
  const y = (clientY - rect.top) / rect.height;
  const nearest = ([["left", x], ["right", 1 - x], ["up", y], ["down", 1 - y]] as [Side, number][]).reduce((best, item) => (item[1] < best[1] ? item : best));
  return { group, side: nearest[1] < EDGE_SHARE ? nearest[0] : "middle" };
}

export function TabGroups(props: TabGroupsProps) {
  const { centre, onMove, onMoveToSide, onResize } = props;
  const [drop, setDrop] = useState<Drop>();
  const [dragged, setDragged] = useState<string>();
  const finish = () => {
    setDrop(undefined);
    setDragged(undefined);
    if (!drop || dragged === undefined) return;
    if ("at" in drop) onMove(dragged, drop.group, drop.at);
    else if (drop.side === "middle") onMove(dragged, drop.group, centre.groups[drop.group]!.tabs.length);
    else onMoveToSide(dragged, drop.group, drop.side);
  };
  const drag = (key: string, clientX: number, clientY: number) => {
    setDragged(key);
    setDrop(dropAt(clientX, clientY));
  };
  return (
    <PaneGrid tree={centre.tree} rowLabel={t("widthOfTheTwoTabGroups")} columnLabel={t("heightOfTheTwoTabGroups")} onResize={onResize}>
      {(group) => <Group key={group} id={group} {...props} drop={drop?.group === group ? drop : undefined} onDrag={drag} onDrop={finish} />}
    </PaneGrid>
  );
}

interface GroupProps extends TabGroupsProps {
  id: string;
  drop: Drop | undefined;
  onDrag: (key: string, clientX: number, clientY: number) => void;
  onDrop: () => void;
}

function Group({ id, drop, centre, face, body, empty, onFocusGroup, onSelect, onPin, onClose, onCloseGroup, onSplit, onTabMenu, onRunMenu, onDrag, onDrop }: GroupProps) {
  const group = centre.groups[id]!;
  const current = currentOf(group);
  const isActive = centre.active === id;
  const isOnly = centre.tree === id;
  const at = drop && "at" in drop ? drop.at : undefined;
  const [folded, setFolded] = useState<ReadonlySet<string>>(new Set());
  const faces = group.tabs.map(face);
  const runs = runsOf(group.tabs, (tab) => faces[group.tabs.indexOf(tab)]!.group?.key ?? "");
  const crowded = crowdedOf(group.tabs, (tab) => faces[group.tabs.indexOf(tab)]!.group?.key ?? "", (tab) => tab.kind === "agent");
  const fold = (key: string) => setFolded((keys) => (keys.has(key) ? new Set([...keys].filter((item) => item !== key)) : new Set([...keys, key])));
  return (
    <section className="fl-card ws-group" data-group={id} data-active={(isActive && !isOnly) || undefined} data-drop={drop && "side" in drop ? drop.side : undefined} aria-label={t("tabGroup")} onFocusCapture={() => onFocusGroup(id)} onPointerDownCapture={() => onFocusGroup(id)}>
      <header className="ws-tabbar">
        <div className="ws-tabs" role="tablist" aria-label={t("tabs")}>
          {runs.map(({ key, items }) => {
            const label = faces[items[0]!.index]!.group;
            const isGrouped = crowded.has(key);
            const isFolded = isGrouped && folded.has(key);
            const hidden = items.filter(({ item }) => isFolded && item !== current).length;
            return (
              <div key={`${key}:${items[0]!.index}`} className="ws-run" role="group" aria-label={label?.label} data-grouped={isGrouped || undefined} data-tree-color={label?.color}>
                {isGrouped && label && (
                  <span className="ws-run-head">
                    <button type="button" className="ws-run-chip" aria-expanded={!isFolded} data-tip={isFolded ? t("tabCountGroupedTabs", { tab: label.tip, count: hidden }) : label.tip} data-tip-side="bottom" onClick={() => fold(key)} onContextMenu={(event) => onRunMenu(event, items[0]!.item, { isFolded, toggle: () => fold(key) })}>
                      {label.label}
                      {hidden > 0 && <small>{hidden}</small>}
                    </button>
                  </span>
                )}
                {items
                  .filter(({ item }) => !isFolded || item === current)
                  .map(({ item: tab, index }) => (
                    <GroupTab
                      key={tabKey(tab)}
                      tab={tab}
                      face={isGrouped ? { ...faces[index]!, name: faces[index]!.groupedName ?? faces[index]!.name, detail: undefined } : faces[index]!}
                      isCurrent={tab === current}
                      hasCaret={at === index}
                      onSelect={() => onSelect(tab)}
                      onPin={() => onPin(tab)}
                      onClose={() => onClose(tab)}
                      onMenu={(event) => onTabMenu(event, tab)}
                      onDrag={(x, y) => onDrag(tabKey(tab), x, y)}
                      onDrop={onDrop}
                    />
                  ))}
              </div>
            );
          })}
          {at !== undefined && at >= group.tabs.length && <i className="ws-caret" />}
        </div>
        <div className="ws-group-actions">
          <IconButton label={t("splitRight")} shortcut="⌘\" onClick={() => onSplit(id, "row")}>
            <SplitRightIcon />
          </IconButton>
          <IconButton label={t("splitDown")} shortcut="⇧⌘\" onClick={() => onSplit(id, "column")}>
            <SplitDownIcon />
          </IconButton>
          {!isOnly && group.tabs.length === 0 && (
            <IconButton label={t("closeGroup")} shortcut="⌘W" onClick={() => onCloseGroup(id)}>
              <CloseIcon />
            </IconButton>
          )}
        </div>
      </header>
      <div className="ws-group-body" role="tabpanel" aria-label={current && face(current).name}>
        {current ? <RenderBoundary resetKey={tabKey(current)} area={face(current).name}>{body(current, isActive)}</RenderBoundary> : empty}
      </div>
    </section>
  );
}

interface GroupTabProps {
  tab: WorkTab;
  face: TabFace;
  isCurrent: boolean;
  hasCaret: boolean;
  onSelect: () => void;
  onPin: () => void;
  onClose: () => void;
  onMenu: (event: MouseEvent) => void;
  onDrag: (clientX: number, clientY: number) => void;
  onDrop: () => void;
}

function GroupTab({ tab, face, isCurrent, hasCaret, onSelect, onPin, onClose, onMenu, onDrag, onDrop }: GroupTabProps) {
  const startDrag = useDrag({ onMove: onDrag, onEnd: onDrop });
  const self = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (isCurrent) self.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [isCurrent]);
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (step !== undefined) {
      const tabs = [...event.currentTarget.closest("[role=tablist]")!.querySelectorAll<HTMLElement>("[role=tab]")];
      tabs[(tabs.indexOf(event.currentTarget) + step + tabs.length) % tabs.length]?.focus();
    } else if (event.key === "Enter" || event.key === " ") onSelect();
    else return;
    event.preventDefault();
  };
  return (
    <>
      {hasCaret && <i className="ws-caret" />}
      <div ref={self} className={classes("ws-tab", isCurrent && "ws-tab-current")} data-tab="" data-preview={isPassing(tab) || undefined} onAuxClick={(event) => event.button === 1 && onClose()} onContextMenu={onMenu}>
        <div
          role="tab"
          tabIndex={isCurrent ? 0 : -1}
          aria-selected={isCurrent}
          aria-label={[face.name, face.detail].filter(Boolean).join(", ")}
          data-tip={face.tip}
          data-tip-side="bottom"
          onPointerDown={startDrag}
          onClick={onSelect}
          onDoubleClick={onPin}
          onKeyDown={onKeyDown}
        >
          {face.icon}
          <span>{face.name}</span>
          {face.detail && <small>{face.detail}</small>}
        </div>
        <IconButton label={t("closeTabTabGroups", { tab: face.name })} shortcut={isCurrent ? "⌘W" : undefined} onClick={onClose}>
          <CloseIcon />
        </IconButton>
      </div>
    </>
  );
}
