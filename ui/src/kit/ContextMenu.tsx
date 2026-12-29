import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import { MenuList } from "./MenuList";
import type { MenuItem } from "./MenuList";

const EDGE = 8;

export interface ContextMenuState {
  label: string;
  items: MenuItem[];
  x: number;
  y: number;
  host: Element;
  onPick: (id: string) => void;
}

export function useContextMenu() {
  const [menu, setMenu] = useState<ContextMenuState>();
  const open = (event: MouseEvent, label: string, items: MenuItem[], onPick: (id: string) => void) => {
    event.preventDefault();
    event.stopPropagation();
    setMenu({ label, items, onPick, x: event.clientX, y: event.clientY, host: (event.currentTarget as Element).closest("dialog, .fl-root") ?? document.body });
  };
  return { menu, open, close: () => setMenu(undefined) };
}

export function ContextMenu({ menu, onClose }: { menu: ContextMenuState; onClose: () => void }) {
  const [spot, setSpot] = useState<CSSProperties>({ left: menu.x, top: menu.y, visibility: "hidden" });
  const frame = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const list = frame.current?.ownerDocument.querySelector<HTMLElement>(".fl-menu[data-context]");
    const width = list?.offsetWidth ?? 0;
    const height = list?.offsetHeight ?? 0;
    setSpot({
      left: Math.max(EDGE, Math.min(menu.x, innerWidth - width - EDGE)),
      top: Math.max(EDGE, menu.y + height + EDGE > innerHeight ? menu.y - height : menu.y),
      maxHeight: innerHeight - 2 * EDGE,
    });
  }, [menu]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("resize", onClose);
    window.addEventListener("blur", onClose);
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("resize", onClose);
      window.removeEventListener("blur", onClose);
      window.removeEventListener("keydown", onKey, true);
    };
  }, []);

  return (
    <div ref={frame} hidden>
      <MenuList key={`${menu.x}:${menu.y}`} label={menu.label} items={menu.items} spot={spot} host={menu.host} onPick={menu.onPick} onClose={onClose} isContext />
    </div>
  );
}
