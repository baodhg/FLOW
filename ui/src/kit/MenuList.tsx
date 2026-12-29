import { useId, useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, ReactNode } from "react";
import { createPortal } from "react-dom";
import { clamp } from "./classes";

export interface MenuItem {
  id: string;
  label: string;
  icon: ReactNode;
  badge?: string;
  tip?: string;
  needsAttention?: boolean;
  disabled?: boolean;
  checked?: boolean;
  isDanger?: boolean;
  startsGroup?: boolean;
}

interface MenuListProps {
  label: string;
  items: MenuItem[];
  spot: CSSProperties;
  host: Element;
  onPick: (id: string) => void;
  onClose: () => void;
  isContext?: boolean;
}

export const EDGE = 8;

const firstUsable = (items: MenuItem[]) => {
  const checked = items.findIndex((item) => item.checked);
  return checked >= 0 ? checked : Math.max(0, items.findIndex((item) => !item.disabled));
};

export function MenuList({ label, items, spot, host, onPick, onClose, isContext = false }: MenuListProps) {
  const [active, setActive] = useState(() => firstUsable(items));
  const list = useRef<HTMLUListElement>(null);
  const id = useId();

  useLayoutEffect(() => {
    if (list.current && list.current.getBoundingClientRect().left < EDGE) Object.assign(list.current.style, { left: `${EDGE}px`, right: "auto" });
  }, [spot]);
  useLayoutEffect(() => {
    list.current?.focus();
    const frame = requestAnimationFrame(() => list.current?.focus());
    return () => cancelAnimationFrame(frame);
  }, []);
  useLayoutEffect(() => {
    list.current?.querySelector("[data-active]")?.scrollIntoView({ block: "nearest" });
  }, [active]);

  const pick = (item: MenuItem | undefined) => {
    if (!item || item.disabled) return;
    onClose();
    onPick(item.id);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const target = { ArrowDown: (active + 1) % items.length, ArrowUp: (active - 1 + items.length) % items.length, Home: 0, End: items.length - 1 }[event.key];
    if (target !== undefined) setActive(target);
    else if (event.key === "Enter" || event.key === " ") pick(items[active]);
    else if (event.key === "Escape" || event.key === "Tab") onClose();
    else return;
    event.preventDefault();
    event.stopPropagation();
  };

  return createPortal(
    <div
      className="fl-palette-layer"
      onMouseDown={(event) => event.target === event.currentTarget && onClose()}
      onContextMenu={(event) => {
        event.preventDefault();
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <ul ref={list} className="fl-menu" data-context={isContext || undefined} role="menu" aria-label={label} tabIndex={-1} aria-activedescendant={`${id}-${clamp(active, 0, items.length - 1)}`} style={spot} onKeyDown={onKeyDown}>
        {items.map((item, index) => (
          <li
            key={item.id}
            id={`${id}-${index}`}
            role={item.checked === undefined ? "menuitem" : "menuitemradio"}
            aria-checked={item.checked}
            aria-disabled={item.disabled || undefined}
            aria-description={item.tip}
            data-active={index === active || undefined}
            data-danger={item.isDanger || undefined}
            data-group={(item.startsGroup && index > 0) || undefined}
            data-tip={item.tip}
            data-tip-tone={item.needsAttention ? "attention" : undefined}
            data-tip-side="right"
            onMouseMove={() => index !== active && setActive(index)}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => pick(item)}
          >
            {item.icon}
            <span>{item.label}</span>
            {item.badge && <em>{item.badge}</em>}
          </li>
        ))}
      </ul>
    </div>,
    host,
  );
}
