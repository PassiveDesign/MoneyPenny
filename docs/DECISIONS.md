# Decisions

Short, dated entries. Future sessions follow these without re-deciding.

- **2026-11-20 — Stack: Tauri 2 + Rust + React/TypeScript.** Standalone
  installable app with its own native window; no browser UI.
- **2026-11-20 — Platform: Linux.** Installers: AppImage, deb, rpm.
- **2026-11-20 — No auto-updater.** Repo stays private; new versions are
  installed manually from draft GitHub Releases.
  *Superseded 2026-12-29:* tags publish directly and a desktop-side job (not
  part of the app) installs them. The app itself still makes no network calls
  for updates.
- **2026-11-20 — Local-first storage in SQLite** in the OS app-data dir.
  No cloud sync.
- **2026-11-20 — Money as integer cents (`i64`)**, never floating point.
- **2026-11-20 — AUD only.** No multi-currency; no currency column needed
  beyond a fixed constant.
- **2026-11-20 — Password required at launch; whole database encrypted with
  SQLCipher.** The key is derived from the password. There is no recovery: a
  forgotten password means the data is unreadable (backups are encrypted too).
  Built into the DB layer from the start (M0), not bolted on later.
- **2026-11-20 — Import target: Default format** (the default format). CSV export is the primary path. Personal
  online-banking exports are limited to a recent window (~3 months / 500
  transactions reported), so the owner should import regularly and duplicate
  detection must handle overlapping files.
- **2026-11-20 — Open banking (CDR) deferred.** CDR data can only flow to
  ACCC-accredited recipients (or their representatives); there is no
  machine-readable direct-to-consumer API. The only route is a paid cloud
  aggregator, which conflicts with local-first. Revisit if that changes.
- **2026-11-20 — Work is planned around usage limits:** small roadmap tasks,
  frequent pushes, HANDOFF.md updated at the end of every session. See AGENTS.md.
- **2026-11-20 — Logic lives in `moneypenny-core`** (`src-tauri/core`), a crate with
  no GUI dependencies; the Tauri crate is a thin shell. Keeps the core
  testable everywhere, including hosts without GTK/WebKit.
- **2026-11-20 — SQLCipher via `rusqlite` `bundled-sqlcipher-vendored-openssl`;
  key derivation is SQLCipher 4's default** (PBKDF2-HMAC-SHA512, 256k
  iterations, random per-file salt). Password passed as passphrase with
  `PRAGMA key`. Migrations are a small in-house runner on `PRAGMA user_version`
  (no extra crate).
- **2026-11-20 — Icons: `lucide-react`** (tree-shaken, only used icons ship).
- **2026-11-20 — No router library yet.** Page switching is a `PageId` state in
  `src/shell/AppShell.tsx`; pages are registered in `src/shell/pages.ts`. Add
  `react-router` only if deep links/history become necessary.
- **2026-11-20 — Money formatting split:** Rust parses and does all arithmetic;
  the UI only formats cents for display with `src/lib/money.ts`
  (`formatCents`), whose tests mirror the Rust `Display` tests. Change both
  together.
- **2026-11-20 — UI tests: Vitest + Testing Library (jsdom)**, run in CI via
  `npm test`. jsdom doesn't blur disabled inputs or do layout, so browser-only
  behaviour needs either a simulated step in the test or a check in the mocked
  browser preview.
- **2026-11-20 — Account kinds:** transaction, offset, savings, credit_card,
  home_loan, loan, super, shares, investment, property, cash, other. Owner's
  accounts are currently all offset accounts. Super/shares/investment/property
  are *valued* kinds (market value via valuations, not bank transactions).
- **2026-11-20 — Offset accounts may link to a home_loan/loan**
  (`offset_for`), several per loan; the link is optional so offsets work
  without the loan being tracked. A loan with linked offsets can't change to a
  non-loan kind.
- **2026-11-20 — Signed balances:** assets positive, liabilities negative
  (net worth = plain sum). The UI may accept "amount owed" as positive for
  liabilities and negate it, but storage is signed.
- **2026-11-20 — Accounts are archived, not deleted.** Active names are unique
  case-insensitively; archiving frees the name.
- **2026-11-20 — Dates use `chrono::NaiveDate`** (no clock features), stored
  as `YYYY-MM-DD` TEXT, serialised as the same string.
- **2026-11-20 — Validation errors** are `DbError::Invalid { field, message }`
  (code `invalid`) and `Conflict { field, message }` (code `conflict`); the UI
  shows `message` on the matching form field.
- **2026-11-20 — One money parser.** Typed amounts go through the
  `parse_money` command (Rust `Money::parse`); the UI never parses money.
  Errors come back as code `invalid_amount` with a friendly message.
- **2026-11-20 — Accounts page loads all accounts (archived included)** and
  filters client-side, so offset links to archived loans can still be named.
- **2026-11-20 — Balance = opening balance + transactions dated on/after the
  opening date** (owner's choice). Older transactions (imported history) are
  stored and listed but already reflected in the opening balance, so they're
  not counted again. Moving the opening date earlier brings them in.
- **2026-11-20 — Transaction amounts are signed from the account's view:**
  money in positive, out negative. At least one of payee / raw description is
  required. Zero amounts allowed.
- **2026-11-20 — Archived accounts accept no new transactions** (or
  transactions moved into them), but their existing history stays editable.
- **2026-11-20 — Columns for later features are added by migrations** with
  `ALTER TABLE ... ADD COLUMN` (nullable, FK allowed): `category_id` (M3),
  `transfer_id` (M2 transfers), `import_hash` (M4). Not pre-created.
- **2026-11-20 — Migration tests upgrade from every older schema version**
  (`upgrades_from_every_older_version`), since the owner's real database
  exists from v0.2.0 onward.
- **2026-11-21 — Transactions are entered as Money out / Money in plus a
  positive amount;** the sign comes from the choice (a typed minus is
  ignored). Display keeps signed amounts.
- **2026-11-21 — Dates display as "5 Nov 2026"** via `src/lib/dates.ts`,
  formatted from the `YYYY-MM-DD` string directly (never through `Date`
  parsing, which can shift the day across timezones).
- **2026-11-21 — Deleting a transaction needs a second click** ("Really
  delete?") in the edit dialog; no undo yet.
- **2026-11-21 — Running balances are computed in SQL** (window function over
  the account's whole history, then filtered/paged), so date filters and
  paging never change the figures. Shown only when the Transactions page is
  filtered to one account; pre-opening rows show "—".
- **2026-11-21 — Transfers are two linked transactions** sharing
  `transfer_id` (the outgoing leg's id), created/updated/deleted together
  in one SQL transaction. Payees are generated ("Transfer to/from X").
  Ordinary edits may change a leg's payee, memo and cleared flag only;
  account/date/amount change via `transfers::update`. Deleting either leg
  deletes both. An existing ordinary transaction can't be converted into a
  transfer (delete and re-add); that may come with import matching (M4).
- **2026-11-21 — Categories are a two-level tree** (groups → categories).
  Groups are `income` or `expense` (for budgets/reports); 11 groups and 47
  Australian-household defaults are seeded by migration 0005 and can be
  renamed/archived. Archive, never delete (like accounts). Active names
  unique per group (groups globally), case-insensitive. Transfers are not
  categorised. `transactions.category_id` added (nullable FK, RESTRICT).
- **2026-11-21 — Import before category assignment.** The owner supplied
  the Default format CSV format, so M4's importer comes next (it saves
  the most typing); M3 assignment/rules follow. default-format dates are MM/DD/YYYY;
  the importer parses that format explicitly, never guesses day/month order.
- **2026-11-21 — Import de-duplication by key, not fuzzy matching.**
  `import_key` = `date|cents|lowercased description|n` where n numbers
  identical rows within one file; stored on the transaction, unique per
  account (migration 0006). Re-importing overlaps skips them; committing
  twice is harmless. Rows matching a hand-entered transaction (same date +
  amount, no key) are `possible_match`; rows before the opening date are
  `before_opening`; both skipped unless ticked. Imported rows are cleared;
  payee is guessed from Eftpos descriptions, bank text kept as description.
  The file's balance chain is checked and the projected balance compared
  with the bank's. The UI reads the file as text (`<input type=file>`), so
  no dialog plugin is needed.
- **2026-11-21 — Category assignment rules.** Only active categories (in
  active groups) can be newly assigned; a transaction keeps an archived
  category it already has. Transfer legs never get a category (rejected on
  edit, skipped in bulk). The TS `TransactionInput.category_id` is required
  so every edit path (e.g. the Cleared toggle) sends it back instead of
  silently clearing it. Bulk assign is per page selection.
- **2026-11-21 — Rules are ordered "contains" matches.** Case-insensitive
  substring of payee, description or either (whitespace collapsed),
  optionally money in/out only; first match by `sort_order` wins. Rules
  fill only missing categories, skip transfers, and rules pointing at
  archived categories are ignored. Applied automatically on import (shown
  in the preview) and on demand ("Apply to uncategorised"). No regexes:
  simpler to explain, and enough for bank text. Rules can be deleted (they
  are settings, not history).
- **2026-11-21 — Budgets carry forward.** A budget amount set for a month
  applies to that month and every later month until changed (one row per
  change in `budgets`, migration 0008), so the owner sets it once. 0 stops
  budgeting from that month; clearing a month's change reverts to the
  earlier amount. Expense categories only. Spent = money out minus refunds
  in the calendar month; transfers never count. Income is reported as a
  total, not budgeted. Rollover: see below.
- **2026-11-21 — Rollover is a per-category option, off by default**
  (owner: "shouldn't carry over by default but make it an option").
  Migration 0009 adds `categories.budget_rollover`. With it on, each
  budgeted month's budget − spent is carried into the next month (negative
  when overspent); a month with no budget resets the carry. Month totals
  exclude carry-overs; the line's `remaining` includes them.
- **2026-11-21 — Order after budgets: dashboard & reports (M6) before
  valuations (M5b)** (owner's choice).
- **2026-11-21 — Report definitions.** Net worth = sum of all account
  balances (archived included); assets = positive balances, debts =
  negative. Month income/spending = money in/out excluding transfers
  (refunds count as income in these totals). Spending by category = net
  per expense category (refunds offset spending) plus uncategorised money
  out only (uncategorised money in isn't treated as a refund).
- **2026-11-21 — Charts are hand-rolled SVG** (`src/components/Charts.tsx`:
  `PairedBarChart`, `LineChart`), no chart library: smaller installer,
  matching style, and each chart carries a visually hidden data table for
  screen readers. The net-worth line scales to the data (not forced to
  include $0) so a mortgage doesn't flatten the trend. Net worth history
  counts each account from its opening date.

- **2026-11-21 — Backups are byte copies of the encrypted file.** A backup is
  the SQLCipher file copied while the database is closed (so the WAL is
  checkpointed and the copy is complete), named `moneypenny-YYYYMMDD-HHMMSS.db`
  and kept in a `backups/` folder beside the database. The copy stays
  encrypted under the same password, so it opens on any machine and needs no
  separate format. The newest 10 are kept; older ones are deleted after each
  backup. The vault keeps the password in memory while unlocked so a backup
  can close and reopen the file without prompting again; it is cleared on
  lock. Restoring verifies the candidate opens (and migrates) before touching
  the live data, keeps the old file as `moneypenny.db.before-restore`, and leaves
  the vault unlocked. The UI confirms before restoring.

- **2026-11-21 — CSV export.** The Transactions page exports what the current filters match (all of it, not just the visible page) to `<app data>/exports/transactions-YYYYMMDD-HHMMSS.csv`, beside the database's `backups` folder. Columns: Date, Account, Payee, Description, Category, Amount, Transfer. Dates are ISO (`2026-11-20`); amounts are signed plain decimals (`-7.99` for money out, no currency symbol or thousands separators); fields containing a comma, quote or newline are quoted with doubled quotes. Rows are oldest first so the file reads like a statement. Exports are not encrypted — they are plain text, so they are the owner's to store or delete.

- **2026-11-21 — Generic CSV import by column mapping.** Default format keeps
  its own parser because its format is fixed. Every other bank's CSV goes
  through a mapping: the owner names the date, description, and either one
  signed amount column or a debit/credit pair; payee and balance are optional.
  Column names are matched against the header row ignoring case and spaces, so
  a mapping survives the bank reordering extra columns. Dates are parsed with
  an explicit format (`mdy`, `dmy`, `ymd`) — never guessed from the data, so a
  day/month mix-up can't silently corrupt history. A file whose header row is
  exactly Default format's `Date,Description,Debit,Credit,Balance` still
  uses the dedicated parser. Mappings are saved as named presets (migration
  0010, `import_presets`, mapping as JSON, names unique case-insensitively);
  saving an existing name replaces it. The importer picks by header row, not
  by file name or bank.

- **2026-11-22 — Valuations for valued accounts.** Super, shares, investment and
  property accounts are tracked by market value, not by bank transactions. A
  valuation is a date plus a signed cents value (assets positive) and an
  optional note; migration 0011 adds `valuations` with one row per account per
  day (`UNIQUE (account_id, date)`), so re-entering a date corrects it rather
  than duplicating it. Editing a valuation onto a date that already has one is
  a conflict, not a silent overwrite. The balance of a valued account is its
  latest valuation; with no valuation it falls back to the opening balance, so
  existing accounts keep working. Valuations only apply to the four valued
  kinds — anything else is rejected. The Accounts page shows "Update value"
  only on those accounts and opens the history with the latest figure
  pre-filled.

- **2026-11-22 — OFX/QFX and QIF import.** OFX arrives in two flavours — old
  SGML (unclosed leaves, `OFXHEADER:` preamble) and XML — so one scanner reads
  both and accepts either. Statements in a currency other than AUD are refused
  rather than converted. QIF dates are ambiguous by nature (the format carries
  no hint), so the owner picks month-first or day-first explicitly, exactly as
  for generic CSV; a wrong guess would silently corrupt history. QIF split
  lines are ignored because the record's total amount is what the bank moved.
  Importer choice is by content, not file extension: OFX/QFX by `OFXHEADER`/
  `<OFX>`, QIF by a `!Type:` header, Default format by its exact column
  row, everything else by column mapping.

- **2026-11-22 — Auto-lock after 15 minutes idle.** The vault locks itself
  after 15 minutes without pointer, key, wheel or touch input, so a window
  left open on a desk doesn't stay unlocked. The check runs on a 30-second
  timer rather than a per-event timeout, so a long-open window with no input
  still locks; activity is read from real DOM events so a paused render isn't
  mistaken for the owner being present. It fires once per unlock. Ctrl+L still
  locks immediately. Fifteen minutes is fixed rather than a setting — the
  owner asked for none, and a wrong setting is worse than a sensible default.
- **2026-11-21 — The look comes from Bedrock UI,** the design system shared
  with TwinKeep, vendored into `src/kit/` by Bedrock UI's
  `scripts/vendor.mjs --esm`. Bedrock UI is its own private repo,
  https://github.com/PassiveDesign/bedrockui. Don't edit `src/kit/`;
  change Bedrock UI and copy it in again. `App.css` holds only MoneyPenny's own
  layout and uses Bedrock UI's tokens (`--bg --pane --text --muted --accent
  --bad …`), never raw colours. MoneyPenny's accent is **gold** (`data-app="moneypenny"`);
  warnings are orange and faults red, the same in every PassiveDesign app.
  Rules in Bedrock UI's `GUIDE.md`; the main one: colour means attention.
- **2026-11-21 — Negative amounts are not red.** A debt is not an alarm: they
  show in plain ink with a minus sign. The `negative` class stays (tests pin
  it) but carries no colour. Red is for faults (errors, failed imports).
- **2026-11-21 — Light or dark follows the system** (`src/lib/theme.ts` sets
  `<html data-mode>`); a preference in Settings can come later.
- **2026-11-21 — Shell is a top bar with tabs and a status bar** (Bedrock
  UI's), not a sidebar: `src/shell/TopBar.tsx`, `StatusBar.tsx`. Pages are
  still registered in `src/shell/pages.ts`; their icons are no longer shown.

- **2026-12-08 — The app is MoneyPenny.** Full rename of the repo, crates,
  identifier (com.passivedesign.moneypenny), UI strings and docs; the
  pre-rename names survive only in git history. Because the app-data
  directory is named after the identifier, the first launch of a renamed
  build moves the old data directory (database + WAL sidecars + backups +
  exports) into the new location before the database is opened — copy,
  verify, then remove; a no-op once the new location has data
  (`core::db::legacy_data`; legacy names kept base64-encoded so the retired
  name stays out of the tree). Old-named backup files keep working: the
  backup listing filters by file extension.

- **2026-12-22 — Critical and High review fixes.** Import rows are identified by
  `import_key`, never by `line`. The rename migration runs between Tauri's
  `build` and `run`, before any window exists; "has data" means a database,
  backups or exports, not webview files. If both databases exist neither is
  touched, and the owner decided the app says so once: a notice with the old
  path, dismissed for good through the `legacy_data_notice_dismissed` key in the
  `meta` table. Backups are ordered by the timestamp in the name, and the one
  just written is never pruned. Backup and restore refuse while another
  connection is open (no single-instance guard). Reports use the latest
  valuation up to each month end; before the first one they use opening balance
  plus transactions, which is what the dashboard already does and refines the
  2026-11-22 entry.

- **2026-12-22 — One running instance.** The app holds a standard-library file
  lock on `<app data dir>.lock`, beside the data folder, from before the rename
  migration until it exits. A second launch exits silently. If the lock can't be
  taken, the app does not start. A lock file rather than the Tauri
  single-instance plugin: no new dependency, and on Linux the plugin runs
  unguarded without a D-Bus session bus. The backup and restore refusal stays as
  a second layer. This replaces "no single-instance guard" in the previous entry.

- **2026-12-28 — Import and restore fixes from the code review.** A new file's
  row is also a `possible_match` when an *imported* transaction has the same
  bank date and amount and its key isn't in the file: the same statement in
  another format (CSV, then OFX) words descriptions differently, so keys alone
  miss it. This extends the 2026-11-21 de-duplication entry; keys still decide
  `duplicate`. The import file picker has no type filter, because Linux dialogs
  filter by MIME type and hid OFX/QFX/QIF; content picks the importer. A backup
  made before a password change is restored with its own password, then
  re-encrypted under the current one, so a restore never changes the password.
