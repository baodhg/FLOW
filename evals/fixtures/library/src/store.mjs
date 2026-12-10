import fs from 'node:fs';
import path from 'node:path';

const FILE = path.join(import.meta.dirname, '..', 'data', 'loans.json');

export function loadLoans(file = FILE) {
  return JSON.parse(fs.readFileSync(file, 'utf8')).map((r) => ({ ...r, start: new Date(r.start), due: new Date(r.due) }));
}
