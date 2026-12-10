export function renderLoan(record) {
  const [y, m, d] = record.due.split('-');
  return `${record.book} — ${record.member} — hạn ${d}/${m}/${y}`;
}
