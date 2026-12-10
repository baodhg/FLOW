import { addDays, daysBetween } from './dates.mjs';

export const LOAN_DAYS = 14;

export function createLoan(member, book, start, days = LOAN_DAYS) {
  if (!member || !book) throw new Error('member and book are required');
  return { member, book, start, due: addDays(start, days) };
}

export function isOverdue(loan, now) {
  return daysBetween(loan.due, now) > 0;
}

export function listOverdue(loans, now) {
  return loans.filter((loan) => isOverdue(loan, now));
}

export function overdueDays(loan, now) {
  return Math.max(0, daysBetween(loan.due, now));
}
