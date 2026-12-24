import { useEffect, useRef } from "react";
import { SearchIcon } from "./icons";
import { Kbd } from "./Kbd";

interface SearchFieldProps {
  label: string;
  placeholder: string;
  value: string;
  onChange: (value: string) => void;
  onSubmit: (value: string) => void;
  shortcutLabel?: string;
  onReveal?: () => void;
}

export function SearchField({ label, placeholder, value, onChange, onSubmit, shortcutLabel, onReveal }: SearchFieldProps) {
  const input = useRef<HTMLInputElement>(null);
  const hasShortcut = shortcutLabel !== undefined;

  useEffect(() => {
    if (!hasShortcut) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey || event.key.toLowerCase() !== "k") return;
      event.preventDefault();
      onReveal?.();
      requestAnimationFrame(() => {
        input.current?.focus();
        input.current?.select();
      });
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [hasShortcut, onReveal]);

  return (
    <form
      className="fl-search"
      role="search"
      onSubmit={(event) => {
        event.preventDefault();
        if (value.trim()) onSubmit(value.trim());
      }}
    >
      <label>
        <SearchIcon />
        <input ref={input} type="search" aria-label={label} placeholder={placeholder} value={value} onChange={(event) => onChange(event.target.value)} />
        {shortcutLabel && <Kbd>{shortcutLabel}</Kbd>}
      </label>
    </form>
  );
}
