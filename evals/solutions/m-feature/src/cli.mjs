import { formatDueDate } from './dates.mjs';
import { listOverdue, renewLoan } from './loans.mjs';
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
  for (const loan of listOverdue(loans, now)) console.log(`${loan.book} — ${loan.member}`);
} else if (command === 'renew') {
  const loan = loans.find((l) => l.book === args[0]);
  try {
    if (!loan) throw new Error(`no loan for ${args[0]}`);
    console.log(`${loan.book} — hạn mới ${formatDueDate(renewLoan(loan, now).due)}`);
  } catch (e) {
    console.error(e.message);
    process.exitCode = 1;
  }
} else {
  console.error('usage: node src/cli.mjs list|late|renew <book> [--now YYYY-MM-DD]');
  process.exitCode = 1;
}
