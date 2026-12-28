import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Kbd } from "./Kbd";

type Side = "top" | "bottom" | "left" | "right";

interface Tip {
  target: HTMLElement;
  text: string;
  keys?: string;
  tone?: string;
  side: Side;
  warm: boolean;
  serial: number;
}

const OPEN_DELAY = 300;
const WARM_WINDOW = 400;
const GAP = 8;
const EDGE = 4;
const CANDIDATES = 'button, a[href], summary, [role="button"], [role="option"], [role="tab"], [role="switch"], [data-tip], [data-tip-overflow]';

function readTip(element: HTMLElement): { text: string; keys?: string } | null {
  const keys = element.dataset.tipKey;
  if (element.dataset.tip) return { text: element.dataset.tip, keys };
  if (element.dataset.tipOverflow !== undefined) {
    const full = element.textContent?.trim();
    return full && element.scrollWidth > element.clientWidth + 1 ? { text: full } : null;
  }
  const label = element.getAttribute("aria-label");
  const visible = [...element.querySelectorAll<HTMLElement>(".fl-kbd")].reduce((text, key) => text.replace(key.innerText, ""), element.innerText).trim();
  if (label && (!visible || !label.startsWith(visible))) return { text: label, keys };
  return null;
}

function findTip(start: EventTarget | null) {
  let element = start instanceof Element ? (start.closest(CANDIDATES) as HTMLElement | null) : null;
  while (element) {
    const tip = readTip(element);
    if (tip) return { element, ...tip };
    element = element.parentElement?.closest(CANDIDATES) as HTMLElement | null;
  }
  return null;
}

function sideOf(element: HTMLElement): Side {
  const asked = element.dataset.tipSide as Side | undefined;
  if (asked) return asked;
  return element.closest(".fl-sidebar") ? "right" : "top";
}

function place(target: DOMRect, box: DOMRect, side: Side) {
  const fits = {
    top: target.top - box.height - GAP >= EDGE,
    bottom: target.bottom + box.height + GAP <= innerHeight - EDGE,
    left: target.left - box.width - GAP >= EDGE,
    right: target.right + box.width + GAP <= innerWidth - EDGE,
  };
  const opposite: Record<Side, Side> = { top: "bottom", bottom: "top", left: "right", right: "left" };
  const final = fits[side] || !fits[opposite[side]] ? side : opposite[side];
  const across = final === "top" || final === "bottom";
  let left = across ? target.left + target.width / 2 - box.width / 2 : final === "right" ? target.right + GAP : target.left - box.width - GAP;
  let top = across ? (final === "top" ? target.top - box.height - GAP : target.bottom + GAP) : target.top + target.height / 2 - box.height / 2;
  left = Math.min(Math.max(left, EDGE), innerWidth - box.width - EDGE);
  top = Math.min(Math.max(top, EDGE), innerHeight - box.height - EDGE);
  return { left, top, side: final };
}

export function TooltipLayer() {
  const [tip, setTip] = useState<Tip | null>(null);
  const [spot, setSpot] = useState<{ left: number; top: number; side: Side } | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const timer = useRef(0);
  const shown = useRef<HTMLElement | null>(null);
  const hiddenAt = useRef(0);
  const serial = useRef(0);

  useEffect(() => {
    const hide = () => {
      clearTimeout(timer.current);
      if (shown.current) hiddenAt.current = performance.now();
      shown.current = null;
      setTip(null);
      setSpot(null);
    };
    const open = (found: NonNullable<ReturnType<typeof findTip>>, delay: number) => {
      clearTimeout(timer.current);
      const warm = shown.current !== null || performance.now() - hiddenAt.current < WARM_WINDOW;
      const show = () => {
        if (!found.element.isConnected) return;
        shown.current = found.element;
        serial.current += 1;
        setSpot(null);
        setTip({ target: found.element, text: found.text, keys: found.keys, tone: found.element.dataset.tipTone, side: sideOf(found.element), warm, serial: serial.current });
      };
      if (warm || delay === 0) show();
      else timer.current = window.setTimeout(show, delay);
    };
    const onOver = (event: PointerEvent) => {
      if (event.pointerType === "touch") return;
      const found = findTip(event.target);
      if (!found) {
        if (shown.current && !shown.current.contains(event.target as Node)) hide();
        else clearTimeout(timer.current);
        return;
      }
      if (found.element === shown.current) return;
      open(found, OPEN_DELAY);
    };
    const onOut = (event: PointerEvent) => {
      const next = event.relatedTarget as Node | null;
      if (next && (shown.current?.contains(next) || findTip(next))) return;
      hide();
    };
    const onFocus = (event: FocusEvent) => {
      const target = event.target as HTMLElement;
      if (!target.matches?.(":focus-visible")) return;
      const found = findTip(target);
      if (found && found.element === target) open(found, 0);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && shown.current) hide();
    };
    document.addEventListener("pointerover", onOver);
    document.addEventListener("pointerout", onOut);
    document.addEventListener("pointerdown", hide, true);
    document.addEventListener("focusin", onFocus);
    document.addEventListener("focusout", hide);
    document.addEventListener("keydown", onKey, true);
    document.addEventListener("scroll", hide, true);
    window.addEventListener("resize", hide);
    window.addEventListener("blur", hide);
    return () => {
      clearTimeout(timer.current);
      document.removeEventListener("pointerover", onOver);
      document.removeEventListener("pointerout", onOut);
      document.removeEventListener("pointerdown", hide, true);
      document.removeEventListener("focusin", onFocus);
      document.removeEventListener("focusout", hide);
      document.removeEventListener("keydown", onKey, true);
      document.removeEventListener("scroll", hide, true);
      window.removeEventListener("resize", hide);
      window.removeEventListener("blur", hide);
    };
  }, []);

  useLayoutEffect(() => {
    if (!tip || !box.current) return;
    box.current.showPopover();
    setSpot(place(tip.target.getBoundingClientRect(), box.current.getBoundingClientRect(), tip.side));
  }, [tip]);

  return (
    <div className="fl-tip-layer" aria-hidden="true">
      {tip && (
        <div
          key={tip.serial}
          ref={box}
          className="fl-tip"
          role="tooltip"
          popover="manual"
          data-tone={tip.tone}
          data-side={spot?.side ?? tip.side}
          data-warm={tip.warm || undefined}
          style={spot ? { left: spot.left, top: spot.top } : { left: 0, top: 0, visibility: "hidden" }}
        >
          <span>{tip.text}</span>
          {tip.keys && <Kbd>{tip.keys}</Kbd>}
        </div>
      )}
    </div>
  );
}
