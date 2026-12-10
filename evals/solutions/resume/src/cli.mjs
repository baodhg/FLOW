import { formatDueDate } from './dates.mjs';
import { listOverdue, overdueDays } from './loans.mjs';
import { loadLoans } from './store.mjs';

const [command, ...args] = process.argv.slice(2);
const flag = (name) => {
  const i = args.indexOf(`--${name}`);
  return i >= 0 ? args[i + 1] : undefined;
};
const now = flag('now') ? new Date(flag('now')) : new Date();
const loans = loadLoans();

if (command === 'list') {
  for (const loan of loans) console.log(`${loan.book} — ${loan.member} — ${formatDueDate(loan.due)}`);
} else if (command === 'late') {
  for (const loan of listOverdue(loans, now)) console.log(`${loan.book} — ${loan.member} — trễ ${overdueDays(loan, now)} ngày`);
} else {
  console.error('usage: node src/cli.mjs list|late [--now YYYY-MM-DD]');
  process.exitCode = 1;
}
