import { useEffect, useId, useState } from "react";
import type { ReactNode } from "react";
import { IconButton } from "./Button";
import { MinusIcon, PlusIcon, UndoIcon } from "./icons";

interface SettingRowProps {
  icon: ReactNode;
  label: string;
  detail?: string;
  labelId?: string;
  detailId?: string;
  resetLabel?: string;
  onReset?: () => void;
  error?: string;
  errorId?: string;
  children?: ReactNode;
}

export function SettingRow({ icon, label, detail, labelId, detailId, resetLabel, onReset, error, errorId, children }: SettingRowProps) {
  return (
    <div className="fl-setting">
      <span className="fl-setting-icon">{icon}</span>
      <div className="fl-setting-text">
        <b id={labelId}>{label}</b>
        {detail && <small id={detailId}>{detail}</small>}
        {error && (
          <small id={errorId} className="fl-setting-error" role="alert">
            {error}
          </small>
        )}
      </div>
      <div className="fl-setting-control">
        {resetLabel && (
          <IconButton label={resetLabel} className="fl-setting-reset" disabled={!onReset} onClick={onReset}>
            <UndoIcon />
          </IconButton>
        )}
        {children}
      </div>
    </div>
  );
}

interface SwitchProps {
  labelledBy: string;
  describedBy?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}

export function Switch({ labelledBy, describedBy, checked, disabled, onChange }: SwitchProps) {
  return (
    <button type="button" role="switch" className="fl-switch" aria-checked={checked} aria-labelledby={labelledBy} aria-describedby={describedBy} disabled={disabled} onClick={() => onChange(!checked)}>
      <i />
    </button>
  );
}

interface StepperProps {
  label: string;
  describedBy?: string;
  value: number;
  min: number;
  max: number;
  step: number;
  unit: string;
  format: (value: number) => string;
  lessLabel: string;
  moreLabel: string;
  onChange: (value: number) => void;
}

export function Stepper({ label, describedBy, value, min, max, step, unit, format, lessLabel, moreLabel, onChange }: StepperProps) {
  const [draft, setDraft] = useState<string | null>(null);
  const shown = draft ?? format(value);
  const limit = (next: number) => Math.min(max, Math.max(min, next));
  const commit = () => {
    if (draft === null) return value;
    const typed = Number(draft);
    const next = draft.trim() && Number.isFinite(typed) ? limit(Math.round(typed)) : value;
    if (next !== value) onChange(next);
    return next;
  };
  const move = (delta: number) => {
    const next = limit(value + delta);
    if (draft !== null) setDraft(String(next));
    if (next !== value) onChange(next);
  };
  return (
    <div className="fl-stepper" role="group" aria-label={label}>
      <IconButton label={lessLabel} disabled={value <= min} onClick={() => move(-step)}>
        <MinusIcon />
      </IconButton>
      <label className="fl-stepper-value">
        <span className="fl-stepper-number">
          <i aria-hidden="true">{shown || "0"}</i>
          <input
            inputMode="numeric"
            role="spinbutton"
            aria-label={label}
            aria-describedby={describedBy}
            aria-valuenow={value}
            aria-valuemin={min}
            aria-valuemax={max}
            aria-valuetext={`${format(value)} ${unit}`}
            value={shown}
            onFocus={() => setDraft(String(value))}
            onChange={(event) => setDraft(event.target.value)}
            onBlur={() => {
              commit();
              setDraft(null);
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") setDraft(String(commit()));
              if (event.key === "Escape") setDraft(String(value));
              if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
              event.preventDefault();
              move(event.key === "ArrowUp" ? step : -step);
            }}
          />
        </span>
        <span aria-hidden="true">{unit}</span>
      </label>
      <IconButton label={moreLabel} disabled={value >= max} onClick={() => move(step)}>
        <PlusIcon />
      </IconButton>
    </div>
  );
}

interface TextSettingProps {
  icon: ReactNode;
  label: string;
  detail: string;
  value: string;
  placeholder: string;
  check: (value: string) => string | undefined;
  resetLabel: string;
  onReset?: () => void;
  onChange: (value: string) => void;
}

export function TextSetting({ icon, label, detail, value, placeholder, check, resetLabel, onReset, onChange }: TextSettingProps) {
  const id = useId();
  const [draft, setDraft] = useState(value);
  const [error, setError] = useState<string>();
  useEffect(() => {
    setDraft(value);
    setError(undefined);
  }, [value]);
  const commit = () => {
    const next = draft.trim();
    const problem = check(next);
    setError(problem);
    if (problem) return;
    setDraft(next);
    if (next !== value) onChange(next);
  };
  const restore = () => {
    setDraft(value);
    setError(undefined);
    onReset?.();
  };
  return (
    <SettingRow icon={icon} label={label} detail={detail} detailId={`${id}-detail`} error={error} errorId={`${id}-error`} resetLabel={resetLabel} onReset={onReset || error ? restore : undefined}>
      <input
        className="fl-field"
        aria-label={label}
        aria-describedby={`${id}-detail${error ? ` ${id}-error` : ""}`}
        aria-invalid={error ? true : undefined}
        placeholder={placeholder}
        spellCheck={false}
        autoCapitalize="off"
        value={draft}
        onChange={(event) => {
          setDraft(event.target.value);
          if (error) setError(check(event.target.value.trim()));
        }}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter") commit();
          if (event.key === "Escape") {
            setDraft(value);
            setError(undefined);
          }
        }}
      />
    </SettingRow>
  );
}
