import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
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
}

interface MenuButtonProps {
  label: string;
  className: string;
  items: MenuItem[];
  onPick: (id: string) => void;
  tip?: string;
  disabled?: boolean;
  align?: "start" | "end";
  children: ReactNode;
}

const EDGE = 8;

export function MenuButton({ label, className, items, onPick, tip, disabled, align = "start", children }: MenuButtonProps) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [spot, setSpot] = useState<CSSProperties>({});
  const trigger = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const id = useId();

  const show = () => {
    const rect = trigger.current!.getBoundingClientRect();
    const room = { top: rect.bottom + 4, minWidth: rect.width, maxHeight: innerHeight - rect.bottom - EDGE - 4 };
    setSpot(align === "end" ? { ...room, right: innerWidth - rect.right } : { ...room, left: rect.left, maxWidth: innerWidth - rect.left - EDGE });
    setActive(Math.max(0, items.findIndex((item) => item.checked)));
    setOpen(true);
  };
  const hide = () => {
    setOpen(false);
    trigger.current?.focus();
  };
  const pick = (item: MenuItem | undefined) => {
    if (!item || item.disabled) return;
    hide();
    onPick(item.id);
  };

  useEffect(() => {
    if (!open) return;
    const close = () => setOpen(false);
    window.addEventListener("resize", close);
    return () => window.removeEventListener("resize", close);
  }, [open]);
  useLayoutEffect(() => {
    if (open) list.current?.focus();
  }, [open]);
  useLayoutEffect(() => {
    if (open) list.current?.querySelector("[data-active]")?.scrollIntoView({ block: "nearest" });
  }, [open, active]);

  const onKeyDown = (event: KeyboardEvent) => {
    const target = { ArrowDown: (active + 1) % items.length, ArrowUp: (active - 1 + items.length) % items.length, Home: 0, End: items.length - 1 }[event.key];
    if (target !== undefined) setActive(target);
    else if (event.key === "Enter" || event.key === " ") pick(items[active]);
    else if (event.key === "Escape" || event.key === "Tab") hide();
    else return;
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    <>
      <button ref={trigger} type="button" className={className} aria-label={label} data-tip={tip} aria-haspopup="menu" aria-expanded={open} disabled={disabled} onClick={show}>
        {children}
      </button>
      {open &&
        createPortal(
          <div className="fl-palette-layer" onMouseDown={(event) => event.target === event.currentTarget && hide()}>
            <ul ref={list} className="fl-menu" role="menu" aria-label={label} tabIndex={-1} aria-activedescendant={`${id}-${clamp(active, 0, items.length - 1)}`} style={spot} onKeyDown={onKeyDown}>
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
          trigger.current?.closest(".fl-root") ?? document.body,
        )}
    </>
  );
}
