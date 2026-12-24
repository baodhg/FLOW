export const count = (value: number) => value.toLocaleString("vi-VN");

const decimal = (value: number, digits: number) =>
  value.toLocaleString("vi-VN", { minimumFractionDigits: digits, maximumFractionDigits: digits });

export interface Quantity {
  value: string;
  unit: string;
}

export const percent = (value: number, digits = 0): Quantity => ({ value: decimal(value, digits), unit: "%" });

export function memorySize(bytes: number): Quantity {
  const mebibytes = bytes / 1024 ** 2;
  if (Math.round(mebibytes) < 1024) return { value: decimal(mebibytes, 0), unit: "MB" };
  return { value: decimal(mebibytes / 1024, 1), unit: "GB" };
}

export function transferRate(bytesPerSecond: number): Quantity {
  if (bytesPerSecond < 999_500) return { value: decimal(bytesPerSecond / 1e3, 0), unit: "KB/s" };
  return { value: decimal(bytesPerSecond / 1e6, bytesPerSecond < 9_950_000 ? 1 : 0), unit: "MB/s" };
}

export const joined = ({ value, unit }: Quantity) => (unit === "%" ? `${value}%` : `${value} ${unit}`);
