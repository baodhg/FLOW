# library

Small lending library used by the front desk and the mobile app.

- `src/dates.mjs` formats dates for people (dd/mm/yyyy).
- `src/loans.mjs` creates loans and finds overdue ones.
- `src/cli.mjs` is the front-desk command line: `node src/cli.mjs list`.
- `data/schema.json` is the loan record shared with the mobile app; `data/loans.json` holds the records.

Run the tests with `npm test`.
