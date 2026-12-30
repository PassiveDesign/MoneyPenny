# Handoff

Rewritten at the end of every session. Read after AGENTS.md.

**Last updated:** 2026-12-28

## Current state

- **v1.1.0 released 2026-12-28:** PRs #2 and #3 merged; Linux packages built by the Release workflow.

- **Design language adopted (branch `design/bedrockui`, PR open):** MoneyPenny
  now looks like TwinKeep via **Bedrock UI** (repo
  `PassiveDesign/bedrockui`), vendored in `src/kit/`
  (tokens, IBM Plex Sans + JetBrains Mono, shared components, timeline
  module). Gold accent; light/dark follows the system (`src/lib/theme.ts`).
  Shell is a top bar with tabs + Lock (`src/shell/TopBar.tsx`) and a status
  bar (`StatusBar.tsx`); `Sidebar.tsx` is gone. `App.css` rewritten on the
  tokens, with the feature-page sections carried over from main (~960 lines);
  component class names unchanged, so all tests stand (182 now, including the
  2 theme tests). Negative amounts are no longer red (see
  DECISIONS). Checked in a mocked browser preview in both modes. No Rust or
  data changes. The account timeline waits for `list_transactions` (roadmap
  D, second item).

### Newest first

- **Code review fixes 1–4 (branch `claude/project-thread-jlklo0`).** OFX/QFX/QIF
  files can be picked, and stay on the OFX importer when the account changes;
  Settings asks for the old password when a backup predates a password change;
  rows already imported from another format are possible matches; "Debit and
  credit columns" works for unrecognised headings. See DECISIONS 2026-12-28.
  Not run: a real app launch and the real file dialog. Tests: 182 core,
  24 shell, 188 UI. The review's findings 5–15 are still open.

- **Single-instance guard.** A second launch now exits silently, before the
  rename migration and before any window; the app does not start if the lock
  can't be taken. See DECISIONS 2026-12-22. Not run: two real app launches (no
  display), anything on Windows, and CI (not pushed). Tests: 180 core, 24 shell,
  184 UI.

- **Layout review fixes 1–5 (branch `claude/project-thread-rqijoq`, 2026-12-28).**
  Bedrock UI's CSS now loads before `App.css`, as intended; the bulk category bar
  sticks to the bottom of the view; marking a row cleared keeps the selection;
  pages open at their top; dialogs start on their first field (or the
  `autoFocus` one) and return focus on close. Checked in Chromium with mocked
  data, not in the real app. Tests: 188 UI. Findings 6–16 are still open.

- **Critical and High review fixes (C1, H1–H4).** OFX rows are ticked by
  `import_key`; the pre-rename migration runs before the window opens, with a
  dismissible notice when old data is left beside current data; backups are
  pruned by date; backup and restore refuse while a second window is open;
  Reports use valuations. See DECISIONS 2026-12-22. Not run: a real app launch
  (no display) and anything on Windows. Medium, Low and Info findings are still
  open. Tests: 177 core, 22 shell, 184 UI.

- **v1.0.0 cut (M8 complete).** Version 1.0.0 in `package.json`,
  `package-lock.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`.
  Icon: gold uppercase "P" on a dark rounded square, all Tauri sizes
  regenerated from `src-tauri/app-icon.png` (Android/iOS sets dropped —
  desktop only). Keyboard shortcuts: Ctrl/Cmd+1–9 jumps to the page at that
  sidebar position (`usePageShortcuts`, `shortcutLabel`), Ctrl/Cmd+L locks;
  sidebar items show the hint in their tooltip. Empty states added to Budgets
  ("No categories to budget yet") and Reports ("Nothing to report yet");
  Transactions, Accounts and Categories already had them. Tests: 163 core,
  21 shell, 180 UI; clippy `-D warnings` and fmt clean.

- **Auto-lock after 15 minutes idle (M7).** `useIdleLock` hook; `AppShell`
  uses it so the vault locks itself after 15 minutes without pointer, key,
  wheel or touch input. Fixed interval, no setting. Tests: 171 UI.

- **OFX/QFX and QIF import.** `import::ofx` reads both OFX flavours (SGML and
  XML) with one tolerant scanner; `import::qif` reads QIF with an explicit
  date format. Commands `preview_ofx_import` and `preview_qif_import`.
  `ImportPage` picks the importer by content: OFX/QFX, then QIF (which asks
  for the date format first), then the default format's header row, then column
  mapping. Tests: 163 core, 21 shell, 167 UI.

- **Valuations for valued accounts (M5b).** Migration 0011 adds `valuations`
  (one row per account per day, `UNIQUE (account_id, date)`); core module
  `moneypenny_core::valuations` with `ValuationInput`, `add` (upserts on the same
  date), `update` (conflicts instead of overwriting another day), `list`,
  `latest_per_account`. `accounts::balances` now returns the latest valuation
  for super/shares/investment/property, falling back to the opening balance
  when there is none. Commands: `list_valuations`, `add_valuation`,
  `update_valuation`. UI: "Update value" on valued accounts opens
  `ValuationForm` — history plus an add/edit form with the latest figure
  pre-filled. Version bumped to 0.10.0. Tests: 151 core, 21 shell, 165 UI.

- **Generic CSV import + presets done.** `moneypenny-core::import::generic`
  (`headers`, `shape`, `guess_mapping`, `validate`, `parse`) and
  `import::presets` (list/save/delete, migration 0010); commands `import_shape`,
  `preview_generic_import`, `list_import_presets`, `save_import_preset`,
  `delete_import_preset`. `ImportPage` picks the importer from the header row:
  The default format's exact columns use the existing parser, anything else
  opens a "Map the columns" form (with date format, amount vs debit/credit,
  optional payee/balance) that can be saved as a named preset. 143 core,
  20 shell, 161 UI tests.

- **M7 CSV export done.** `moneypenny-core::export` writes the transactions matching the filters to `exports/transactions-<stamp>.csv` (plain text, signed amounts, oldest first). Command `export_transactions`; "Export CSV" button on the Transactions page. 130 core tests (5 new), 157 UI tests (4 new); checked in the browser preview. `errorMessage` now returns the message for plain `Error` objects instead of "Error: …".
- **v0.7.0 built as a draft release** (run 44894810100, both platforms green):
  `MoneyPenny_0.7.0_x64-setup.exe` 3.5 MB, `.msi` 4.7 MB, `.AppImage` 79.8 MB,
  `.deb` 5.2 MB, `.rpm` 5.2 MB. CI 44894354054: 125 core, 17 shell, 153 UI
  tests. Awaiting the owner's smoke test; publish with
  `gh release edit v0.7.0 --draft=false --latest` once it passes.
- **M7 backup/restore done** (commit `1f23523` and earlier): copies are byte
  copies of the encrypted database kept beside it (newest 10); Settings has
  Back up now / Restore with a confirmation; restore leaves
  `moneypenny.db.before-restore` behind. Core `backup` module + 4 commands.
  The shell crate has no `chrono`; core supplies the timestamp
  (`backup_now()`; `backup_at()` for tests). Core compiles here; the shell
  only in CI, so shell-only mistakes surface in CI.
- **v0.6.0 draft** still exists and is superseded by v0.7.0; delete it when
  convenient.

## Next task

0. Merge the code review fixes and rebuild the `v1.0.0` draft from them before
   smoke-testing; the existing draft doesn't have them.
1. Smoke-test `v1.0.0` (draft; Linux assets only). Install over the oldest
   database you have and verify the v9 → v11 upgrade on first unlock. Then
   `gh release edit v1.0.0 --draft=false --latest` and delete the older drafts
   (v0.8.0, v0.9.0).
2. Optional M4: PDF statement import; open banking only if a local-only path
   appears.

## Open questions for the owner

- Default CSV format: need the header row and one example of the
  date/amount format (made-up values are fine) before the M4 importer.
- Does the export menu also offer OFX/QFX/QIF?

## Environment notes

- The dev host now HAS the GTK/WebKit dev packages (webkit2gtk-4.1, gtk+-3.0
  and libsoup-3.0 all resolve in pkg-config), so the Tauri shell crate can be
  checked locally: `cd src-tauri && cargo clippy -p moneypenny --all-targets -- -D
  warnings`. The first run builds Tauri and is slow, but it catches
  shell-only mistakes before they cost a CI round trip. `cargo test -p
  moneypenny-core` stays the fast inner loop.
- Cold `moneypenny-core` build takes ~80s (SQLCipher + vendored OpenSSL).
- **Vitest needs Node 22+.** The system Node is 20.19, and jsdom 31 pulls
  undici 8 which fails on Node 20 (`reading 'toString'`/forks pool errors).
  Run the UI tests with a newer Node on PATH:
  `export PATH=/home/mathew/.hermes/tools/node-26.12.1-linux-x64/bin:$PATH`.
- `gh` lives at `~/.local/bin/gh`; Rust via rustup in `~/.cargo`.

## CI setup

- The repo is **public**, so GitHub-hosted runners are free again and the
  workflows use one (`ubuntu-22.04`).
- A self-hosted runner was registered on the dev host
  (`~/actions-runner-moneypenny`, name `moneypenny-local`) while the account's Actions
  spending limit blocked hosted runners. It has been **stopped and
  deregistered** — the directory can be deleted.

## Half-done work

None.
