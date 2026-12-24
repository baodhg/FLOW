import type { FormEvent, ReactNode } from "react";
import { Button } from "./Button";
import { classes } from "./classes";

interface InputBarProps {
  label: string;
  placeholder?: string;
  submitLabel: string;
  submitIcon: ReactNode;
  value: string;
  onChange: (value: string) => void;
  onSubmit: (value: string) => void;
  disabled?: boolean;
  variant?: "raised" | "sunken";
}

export function InputBar({ label, placeholder, submitLabel, submitIcon, value, onChange, onSubmit, disabled, variant = "raised" }: InputBarProps) {
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const trimmed = value.trim();
    if (trimmed && !disabled) onSubmit(trimmed);
  };
  return (
    <form className={classes("fl-input-bar", `fl-input-${variant}`)} onSubmit={submit}>
      <input aria-label={label} placeholder={placeholder} value={value} disabled={disabled} onChange={(event) => onChange(event.target.value)} />
      <Button icon={submitIcon} type="submit" variant="primary" disabled={disabled}>
        {submitLabel}
      </Button>
    </form>
  );
}
