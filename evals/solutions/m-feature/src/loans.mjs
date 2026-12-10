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

export const MAX_RENEWALS = 2;

export function renewLoan(loan, now, days = 7) {
  const renewals = loan.renewals ?? 0;
  if (isOverdue(loan, now)) throw new Error('loan is overdue');
  if (renewals >= MAX_RENEWALS) throw new Error('loan was already renewed twice');
  return { ...loan, due: addDays(loan.due, days), renewals: renewals + 1 };
}
