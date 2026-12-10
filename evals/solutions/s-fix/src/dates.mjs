const pad = (n) => String(n).padStart(2, '0');

export function formatDueDate(date) {
  return `${pad(date.getDate())}/${pad(date.getMonth() + 1)}/${date.getFullYear()}`;
}

export function addDays(date, days) {
  const next = new Date(date);
  next.setDate(next.getDate() + days);
  return next;
}

export function daysBetween(from, to) {
  return Math.floor((to - from) / 86_400_000);
}
