export function renderLoan(record) {
  const [y, m, d] = record.due.split('-');
  const line = `${record.book} — ${record.member} — hạn ${d}/${m}/${y}`;
  return record.renewals > 0 ? `${line} — gia hạn ${record.renewals} lần` : line;
}
