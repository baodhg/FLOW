import { useEffect, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { MenuList } from "./MenuList";
import type { MenuItem } from "./MenuList";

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
  const [spot, setSpot] = useState<CSSProperties>();
  const trigger = useRef<HTMLButtonElement>(null);

  const show = () => {
    const rect = trigger.current!.getBoundingClientRect();
    const room = { top: rect.bottom + 4, minWidth: rect.width, maxHeight: innerHeight - rect.bottom - EDGE - 4 };
    setSpot(align === "end" ? { ...room, right: innerWidth - rect.right } : { ...room, left: rect.left, maxWidth: innerWidth - rect.left - EDGE });
  };
  const hide = () => {
    setSpot(undefined);
    trigger.current?.focus();
  };

  useEffect(() => {
    if (!spot) return;
    const close = () => setSpot(undefined);
    window.addEventListener("resize", close);
    return () => window.removeEventListener("resize", close);
  }, [spot]);

  return (
    <>
      <button ref={trigger} type="button" className={className} aria-label={label} data-tip={tip} aria-haspopup="menu" aria-expanded={spot !== undefined} disabled={disabled} onClick={show}>
        {children}
      </button>
      {spot && <MenuList label={label} items={items} spot={spot} host={trigger.current?.closest("dialog, .fl-root") ?? document.body} onPick={onPick} onClose={hide} />}
    </>
  );
}
