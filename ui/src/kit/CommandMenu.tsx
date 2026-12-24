import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { createPortal, flushSync } from "react-dom";
import { SearchIcon } from "./icons";
import { Kbd } from "./Kbd";
import { useMorph } from "./useMorph";

export interface Command {
  id: string;
  label: string;
  group: string;
  icon: ReactNode;
  shortcut?: string;
}

interface CommandMenuProps {
  label: string;
  placeholder: string;
  shortcutLabel: string;
  closeLabel: string;
  commands: Command[];
  emptyLabel: (query: string) => string;
  onRun: (id: string) => void;
}

const fold = (text: string) => text.normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/đ/g, "d").replace(/Đ/g, "D").toLowerCase();

export function CommandMenu({ label, placeholder, shortcutLabel, closeLabel, commands, emptyLabel, onRun }: CommandMenuProps) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const [anchor, setAnchor] = useState({ left: 12, top: 12, width: 36, height: 36 });
  const { panel: palette, closing, grow, shrink } = useMorph<HTMLDivElement>(".fl-palette-close, .fl-palette ul, .fl-palette-empty");
  const trigger = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const returnFocus = useRef<HTMLElement | null>(null);
  const id = useId();
  const words = fold(query.trim()).split(/\s+/).filter(Boolean);
  const rank = (command: Command) => {
    const name = fold(command.label);
    if (words.every((word) => name.includes(word))) return words.length > 0 && name.startsWith(words[0]!) ? 0 : 1;
    return words.every((word) => fold(`${command.label} ${command.group}`).includes(word)) ? 2 : -1;
  };
  const matches = commands
    .map((command, order) => ({ command, order, rank: rank(command) }))
    .filter((entry) => entry.rank >= 0)
    .sort((a, b) => a.rank - b.rank || a.order - b.order)
    .map((entry) => entry.command);
  const current = Math.min(active, Math.max(0, matches.length - 1));

  const show = () => {
    returnFocus.current = document.activeElement as HTMLElement | null;
    const rect = trigger.current?.getBoundingClientRect();
    setAnchor(rect && rect.width > 0 ? { left: rect.left - 6, top: rect.top - 6, width: rect.width + 12, height: rect.height + 12 } : { left: 8, top: 8, width: 48, height: 48 });
    closing.current = false;
    setQuery("");
    setActive(0);
    setOpen(true);
  };

  const focusBack = () => {
    const candidates = [trigger.current, returnFocus.current, trigger.current?.closest(".fl-root")?.querySelector<HTMLElement>(".fl-sidebar-toggle")];
    candidates.find((element) => element && element.isConnected && element.offsetParent)?.focus();
  };

  useLayoutEffect(() => {
    if (open) grow(anchor);
  }, [open]);

  const reopen = () => {
    grow(anchor);
    requestAnimationFrame(() => palette.current?.querySelector("input")?.focus());
  };

  const close = (after?: () => void) => {
    shrink(anchor, () => {
      flushSync(() => setOpen(false));
      after?.();
    });
  };

  const hide = () => close(() => requestAnimationFrame(focusBack));

  const run = (command: Command | undefined) => {
    if (!command) return;
    onRun(command.id);
    close(() =>
      requestAnimationFrame(() => {
        if (document.activeElement && document.activeElement !== document.body) return;
        focusBack();
      }),
    );
  };

  useEffect(() => {
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey || event.key.toLowerCase() !== "k") return;
      event.preventDefault();
      if (!open) show();
      else if (closing.current) reopen();
      else hide();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  useLayoutEffect(() => {
    if (palette.current && !("moving" in palette.current.dataset)) list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [current]);

  const onKeyDown = (event: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step !== undefined && matches.length > 0) {
      event.preventDefault();
      setActive((current + step + matches.length) % matches.length);
    } else if (event.key === "Home" || event.key === "End") {
      event.preventDefault();
      setActive(event.key === "Home" ? 0 : matches.length - 1);
    } else if (event.key === "Enter") {
      event.preventDefault();
      run(matches[current]);
    } else if (event.key === "Escape") {
      event.preventDefault();
      hide();
    }
  };

  return (
    <>
      <button ref={trigger} type="button" className="fl-palette-trigger" aria-label={label} data-tip-key={shortcutLabel} data-tip-side="right" aria-haspopup="dialog" aria-expanded={open} onClick={show}>
        <SearchIcon />
        <span>{placeholder}</span>
        <Kbd>{shortcutLabel}</Kbd>
      </button>
      {open &&
        createPortal(
        <div className="fl-palette-layer" onMouseDown={(event) => event.target === event.currentTarget && hide()}>
          <div ref={palette} className="fl-palette" role="dialog" aria-label={label} style={{ left: anchor.left, top: anchor.top, minWidth: anchor.width }}>
            <label className="fl-palette-input">
              <SearchIcon />
              <input
                autoFocus
                role="combobox"
                aria-label={label}
                aria-expanded="true"
                aria-controls={`${id}-list`}
                aria-activedescendant={matches.length > 0 ? `${id}-${matches[current]!.id}` : undefined}
                aria-autocomplete="list"
                placeholder={placeholder}
                value={query}
                onChange={(event) => {
                  setQuery(event.target.value);
                  setActive(0);
                }}
                onKeyDown={onKeyDown}
              />
              <button type="button" className="fl-palette-close" onClick={hide}>
                <Kbd>{closeLabel}</Kbd>
              </button>
            </label>
            <ul ref={list} id={`${id}-list`} role="listbox" aria-label={label}>
              {matches.map((command, index) => (
                <li
                  key={command.id}
                  id={`${id}-${command.id}`}
                  role="option"
                  aria-selected={index === current}
                  onMouseMove={() => index !== current && setActive(index)}
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={() => run(command)}
                >
                  <span className="fl-palette-icon">{command.icon}</span>
                  <span className="fl-palette-text">
                    <b>{command.label}</b>
                    <small>{command.group}</small>
                  </span>
                  {command.shortcut && <Kbd>{command.shortcut}</Kbd>}
                </li>
              ))}
            </ul>
            {matches.length === 0 && (
              <p className="fl-palette-empty" role="status">
                {emptyLabel(query.trim())}
              </p>
            )}
          </div>
        </div>,
        trigger.current?.closest(".fl-root") ?? document.body,
      )}
    </>
  );
}
