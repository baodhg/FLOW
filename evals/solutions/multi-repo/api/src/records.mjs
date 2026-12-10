const iso = (date) => date.toISOString().slice(0, 10);

export function toRecord(loan) {
  return { member: loan.member, book: loan.book, due: iso(loan.due), renewals: loan.renewals ?? 0 };
}
