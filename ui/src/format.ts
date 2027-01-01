import { currentLocale, t } from "./language.ts";

export const count = (value: number) => value.toLocaleString(currentLocale());

const decimal = (value: number, digits: number) =>
  value.toLocaleString(currentLocale(), { minimumFractionDigits: digits, maximumFractionDigits: digits });

export interface Quantity {
  value: string;
  unit: string;
}

export const percent = (value: number, digits = 0): Quantity => ({ value: decimal(value, digits), unit: "%" });

export function fileSize(bytes: number): Quantity {
  if (bytes < 1000) return { value: count(bytes), unit: "B" };
  if (bytes < 999_500) return { value: decimal(bytes / 1e3, 0), unit: "KB" };
  return { value: decimal(bytes / 1e6, 1), unit: "MB" };
}

export function memorySize(bytes: number): Quantity {
  const mebibytes = bytes / 1024 ** 2;
  if (Math.round(mebibytes) < 1000) return { value: decimal(mebibytes, 0), unit: "MB" };
  return { value: decimal(mebibytes / 1024, 1), unit: "GB" };
}

export function diskSize(bytes: number): Quantity {
  if (bytes < 1e12) return { value: decimal(bytes / 1e9, 0), unit: "GB" };
  return { value: decimal(bytes / 1e12, 2), unit: "TB" };
}

export function totalSize(bytes: number): string {
  if (bytes < 1e9) return joined({ value: decimal(bytes / 1e6, 0), unit: "MB" });
  return joined(bytes < 1e12 ? { value: decimal(bytes / 1e9, 1), unit: "GB" } : diskSize(bytes));
}

export function transferRate(bytesPerSecond: number): Quantity {
  if (bytesPerSecond < 999_500) return { value: decimal(bytesPerSecond / 1e3, 0), unit: "KB/s" };
  return { value: decimal(bytesPerSecond / 1e6, bytesPerSecond < 9_950_000 ? 1 : 0), unit: "MB/s" };
}

export const joined = ({ value, unit }: Quantity) => (unit === "%" ? `${value}%` : `${value} ${unit}`);

const SHOWN_DIGITS = 4;

export function sessionNumber(id: number): string {
  const digits = String(id);
  return `#${digits.slice(-SHOWN_DIGITS)}`;
}

export function shortAge(at: number, now = Date.now()): string {
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return t("now");
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h`;
  return `${Math.floor(hours / 24)}d`;
}

export const exactTime = (at: number) => new Date(at).toLocaleString(currentLocale(), { hour: "2-digit", minute: "2-digit", day: "2-digit", month: "2-digit", year: "numeric" });
