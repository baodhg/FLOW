import type { ButtonHTMLAttributes, ReactNode } from "react";
import { classes } from "./classes";
import { Kbd } from "./Kbd";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon: ReactNode;
  variant?: "primary" | "secondary" | "danger";
  shortcutLabel?: string;
}

export function Button({ icon, variant = "secondary", shortcutLabel, className, type = "button", children, ...rest }: ButtonProps) {
  return (
    <button type={type} className={classes("fl-button", `fl-button-${variant}`, className)} {...rest}>
      {icon}
      {children}
      {shortcutLabel && <Kbd>{shortcutLabel}</Kbd>}
    </button>
  );
}

interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  label: string;
  shortcut?: string;
  isDanger?: boolean;
}

export function IconButton({ label, shortcut, isDanger, className, type = "button", ...rest }: IconButtonProps) {
  return <button type={type} aria-label={label} data-tip-key={shortcut} data-danger={isDanger || undefined} className={classes("fl-icon-button", className)} {...rest} />;
}
