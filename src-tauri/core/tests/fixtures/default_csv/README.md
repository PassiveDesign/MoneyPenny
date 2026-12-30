# Default CSV format fixtures

**Synthetic data only. Never put real exports in this repo.**

- ASCII, CRLF line endings, no byte-order mark.
- Header: `Date,Description,Debit,Credit,Balance`.
- `Date` is **MM/DD/YYYY**.
- `Debit` = money out, `Credit` = money in, plain positive decimals with no
  `$` or thousands separators; the other column is empty.
- `Balance` = account balance after the row.
- `Description` is space-padded, e.g.
  `Eftpos Debit                  01Jan09:00  Example Shop  \     Sometown     Au`
  (type, card date and time `DDMonHH:MM`, merchant, `\`, suburb, country).
- The file has no account identifier, so the user chooses the account.
- Trailing rows of `,,,,` must be ignored.

`synthetic_export.csv` follows this format with made-up merchants. Its
balances chain correctly, newest first.
