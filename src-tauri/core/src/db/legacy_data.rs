//! One-time migration of the pre-rename app-data directory.
//!
//! Tauri names the app-data directory after the bundle identifier, so changing
//! the identifier moves the directory the database, backups and exports live
//! in. On the first launch of a renamed build the new directory holds no data
//! yet (on Linux the webview may already have written its own files there); if
//! the pre-rename directory exists, its contents are copied into a
//! staging directory beside the new one, verified against the original, and
//! only then swapped into place. The pre-rename directory is removed last, so
//! a failure at any earlier step leaves the original data untouched and the
//! next launch simply retries. Once the new directory holds data (a database,
//! backups or exports; webview files do not count) the migration is a no-op,
//! which makes it safe to run on every startup.
//!
//! The retired names are kept base64-encoded so they never appear in the
//! working tree.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{Database, DbError};

/// Directory name the app-data folder carried before the rename, base64-encoded.
const LEGACY_DATA_DIR_B64: &str = "Y29tLnBhc3NpdmVkZXNpZ24ucGx1dHVz";

/// Database file name carried before the rename, base64-encoded.
const LEGACY_DB_FILE_B64: &str = "cGx1dHVzLmRi";

/// `meta` key set once the user has dismissed the old-data notice.
const NOTICE_DISMISSED_KEY: &str = "legacy_data_notice_dismissed";

/// What a migration attempt did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MigrationOutcome {
    /// The legacy directory was moved into the new location during this call.
    pub migrated: bool,
    /// The legacy directory could not be removed afterwards. Its contents are
    /// already safe in the new location; the leftover folder can be deleted.
    pub legacy_left_behind: bool,
}

impl MigrationOutcome {
    /// Nothing was moved.
    fn none() -> Self {
        Self {
            migrated: false,
            legacy_left_behind: false,
        }
    }
}

/// Directory name the app-data folder carried before the rename.
pub fn legacy_data_dir_name() -> String {
    decode_b64(LEGACY_DATA_DIR_B64)
}

/// Database file name carried before the rename.
pub fn legacy_db_file_name() -> String {
    decode_b64(LEGACY_DB_FILE_B64)
}

/// Migrate the pre-rename app-data directory that sits beside `new_dir`.
///
/// Call this before the database is opened. A missing parent directory or a
/// missing legacy directory is a no-op.
pub fn migrate_app_data_dir(new_dir: &Path) -> io::Result<MigrationOutcome> {
    let Some(parent) = new_dir.parent() else {
        return Ok(MigrationOutcome::none());
    };
    let old = parent.join(legacy_data_dir_name());
    migrate_legacy_data_dir(&old, new_dir)
}

/// Where pre-rename data still sits beside `data_dir`, unless the user has
/// already dismissed the notice about it. When both directories exist the
/// migration leaves the old one alone, so this is how the user learns of it.
pub fn leftover_notice(db: &Database, data_dir: &Path) -> Result<Option<PathBuf>, DbError> {
    let Some(parent) = data_dir.parent() else {
        return Ok(None);
    };
    let old = parent.join(legacy_data_dir_name());
    if !old.is_dir() {
        return Ok(None);
    }
    let dismissed: bool = db.conn().query_row(
        "SELECT EXISTS (SELECT 1 FROM meta WHERE key = ?1)",
        [NOTICE_DISMISSED_KEY],
        |r| r.get(0),
    )?;
    Ok((!dismissed).then_some(old))
}

/// Stop [`leftover_notice`] reporting. Stored in the database's `meta` table.
pub fn dismiss_leftover_notice(db: &Database) -> Result<(), DbError> {
    db.conn().execute(
        "INSERT OR IGNORE INTO meta (key, value) VALUES (?1, '1')",
        [NOTICE_DISMISSED_KEY],
    )?;
    Ok(())
}

/// Whether `dir` holds MoneyPenny data, as opposed to only the files the
/// webview keeps in the same directory on Linux.
fn holds_app_data(dir: &Path) -> io::Result<bool> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let extension = path.extension().and_then(|e| e.to_str());
        if name.starts_with(super::DB_FILE_NAME)
            || matches!(extension, Some("db" | "before-restore" | "restore-new"))
        {
            return Ok(true);
        }
        let data_folder = name == crate::backup::BACKUP_DIR || name == crate::export::EXPORT_DIR;
        if data_folder && path.is_dir() && fs::read_dir(&path)?.next().is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Move `old` into `new`: copy, verify, swap, then remove the original.
///
/// Returns a no-op outcome without touching anything when `old` is not a
/// directory, when `new` already holds data (a database, backups or exports;
/// webview files do not count), or when `new` is not a directory.
pub fn migrate_legacy_data_dir(old: &Path, new: &Path) -> io::Result<MigrationOutcome> {
    if !old.is_dir() {
        return Ok(MigrationOutcome::none());
    }

    // Never clobber data that is already in the new location.
    if new.exists() && (!new.is_dir() || holds_app_data(new)?) {
        return Ok(MigrationOutcome::none());
    }

    let Some(file_name) = new.file_name() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "new data directory has no file name",
        ));
    };
    let mut staging_name = file_name.to_os_string();
    staging_name.push(".migrating");
    let staging = new.with_file_name(staging_name);

    // A leftover staging directory is the remnant of an interrupted run: the
    // original is still intact, so discard the partial copy and start again.
    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }

    if let Err(error) = prepare_staging(old, &staging) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }

    // The swap: all three directories are siblings, so each rename is atomic on
    // one volume. What is set aside holds no app data (checked above).
    let mut aside_name = file_name.to_os_string();
    aside_name.push(".webview-old");
    let aside = new.with_file_name(aside_name);
    if new.exists() {
        if aside.exists() {
            fs::remove_dir_all(&aside)?;
        }
        fs::rename(new, &aside)?;
    }
    if let Err(error) = fs::rename(&staging, new) {
        if aside.exists() {
            let _ = fs::rename(&aside, new);
        }
        return Err(error);
    }
    let _ = fs::remove_dir_all(&aside);

    // Data is safe in `new`; a failure here is not fatal.
    let legacy_left_behind = fs::remove_dir_all(old).is_err();

    Ok(MigrationOutcome {
        migrated: true,
        legacy_left_behind,
    })
}

/// Copy `old` into `staging` and verify the copy and the database rename.
fn prepare_staging(old: &Path, staging: &Path) -> io::Result<()> {
    fs::create_dir_all(staging)?;
    copy_tree(old, staging)?;
    if !trees_match(old, staging)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "copied app data does not match the original",
        ));
    }
    rename_legacy_database(staging)
}

/// Recursively copy directories and regular files from `from` into `to`.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let source = entry.path();
        let target = to.join(entry.file_name());
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            copy_tree(&source, &target)?;
        } else if file_type.is_file() {
            fs::copy(&source, &target)?;
        }
        // Anything else (symlinks, sockets) is not part of the app-data layout
        // and is ignored by `snapshot` too, so the comparison stays consistent.
    }
    Ok(())
}

/// Whether two trees hold the same directories and same-sized files.
fn trees_match(a: &Path, b: &Path) -> io::Result<bool> {
    Ok(snapshot(a)? == snapshot(b)?)
}

/// Sorted set of `(relative path, is directory, file size)` for a tree.
fn snapshot(root: &Path) -> io::Result<BTreeSet<(PathBuf, bool, u64)>> {
    let mut entries = BTreeSet::new();
    collect_snapshot(root, root, &mut entries)?;
    Ok(entries)
}

fn collect_snapshot(
    root: &Path,
    dir: &Path,
    entries: &mut BTreeSet<(PathBuf, bool, u64)>,
) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let relative = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            entries.insert((relative, true, 0));
            collect_snapshot(root, &path, entries)?;
        } else if file_type.is_file() {
            entries.insert((relative, false, entry.metadata()?.len()));
        }
    }
    Ok(())
}

/// Rename the database file (and its WAL sidecars) to the current name.
///
/// The WAL holds pages that have not been checkpointed into the main file yet,
/// so it has to travel with the database. Other files keep the names they were
/// copied with: old-named backups stay listable because the backup listing
/// filters on the `.db` extension rather than on a name prefix.
fn rename_legacy_database(staging: &Path) -> io::Result<()> {
    let legacy = legacy_db_file_name();
    let current = super::DB_FILE_NAME;

    for suffix in ["", "-wal", "-shm"] {
        let from = staging.join(format!("{legacy}{suffix}"));
        if !from.is_file() {
            continue;
        }
        let to = staging.join(format!("{current}{suffix}"));
        if to.exists() {
            continue;
        }
        fs::rename(&from, &to)?;
    }
    Ok(())
}

/// Value of one base64 alphabet character.
fn b64_value(byte: u8) -> u32 {
    match byte {
        b'A'..=b'Z' => u32::from(byte - b'A'),
        b'a'..=b'z' => u32::from(byte - b'a') + 26,
        b'0'..=b'9' => u32::from(byte - b'0') + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("legacy-name constants are valid base64"),
    }
}

/// Decode a standard-alphabet base64 string into text.
fn decode_b64(input: &str) -> String {
    let mut decoded = Vec::with_capacity(input.len() / 4 * 3);
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    for byte in input.bytes() {
        if byte == b'=' {
            break;
        }
        acc = (acc << 6) | b64_value(byte);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            decoded.push((acc >> bits) as u8);
        }
    }
    String::from_utf8(decoded).expect("legacy-name constants decode to UTF-8")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::DB_FILE_NAME;

    /// The new bundle-identifier directory name used by the tests.
    const NEW_DIR_NAME: &str = "com.passivedesign.moneypenny";

    /// Seed a synthetic pre-rename layout at `root`; return `(old, new)`.
    fn seed_legacy(root: &Path) -> (PathBuf, PathBuf) {
        let old = root.join(legacy_data_dir_name());
        let new = root.join(NEW_DIR_NAME);
        let legacy_db = legacy_db_file_name();
        fs::create_dir_all(old.join("backups")).unwrap();
        fs::create_dir_all(old.join("exports")).unwrap();
        fs::write(old.join(&legacy_db), b"legacy-db-bytes").unwrap();
        fs::write(old.join(format!("{legacy_db}-wal")), b"wal-bytes").unwrap();
        let backup = format!("{legacy_db}-20261121-090000.db");
        fs::write(old.join("backups").join(backup), b"backup-bytes").unwrap();
        fs::write(old.join("exports").join("one.csv"), b"a,b").unwrap();
        (old, new)
    }

    #[test]
    fn moves_a_legacy_layout_into_the_new_dir() {
        let root = tempfile::tempdir().unwrap();
        let (old, new) = seed_legacy(root.path());

        let outcome = migrate_legacy_data_dir(&old, &new).unwrap();

        assert!(outcome.migrated);
        assert!(!outcome.legacy_left_behind);
        assert_eq!(
            fs::read(new.join(DB_FILE_NAME)).unwrap(),
            b"legacy-db-bytes"
        );
        let wal = new.join(format!("{DB_FILE_NAME}-wal"));
        assert_eq!(fs::read(wal).unwrap(), b"wal-bytes");
        // Backups and exports are data: they keep their original names.
        let legacy_db = legacy_db_file_name();
        let backup = format!("{legacy_db}-20261121-090000.db");
        let backup_path = new.join("backups").join(backup);
        assert_eq!(fs::read(backup_path).unwrap(), b"backup-bytes");
        let export = new.join("exports").join("one.csv");
        assert_eq!(fs::read(export).unwrap(), b"a,b");
        assert!(!old.exists());
    }

    #[test]
    fn second_call_is_a_no_op() {
        let root = tempfile::tempdir().unwrap();
        let (old, new) = seed_legacy(root.path());
        migrate_legacy_data_dir(&old, &new).unwrap();

        let outcome = migrate_legacy_data_dir(&old, &new).unwrap();

        assert!(!outcome.migrated);
        let db = fs::read(new.join(DB_FILE_NAME)).unwrap();
        assert_eq!(db, b"legacy-db-bytes");
    }

    #[test]
    fn no_op_when_new_already_has_data() {
        let root = tempfile::tempdir().unwrap();
        let (old, new) = seed_legacy(root.path());
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join("existing.db"), b"current-data").unwrap();

        let outcome = migrate_legacy_data_dir(&old, &new).unwrap();

        assert!(!outcome.migrated);
        assert!(old.exists());
        assert_eq!(
            fs::read(old.join(legacy_db_file_name())).unwrap(),
            b"legacy-db-bytes"
        );
        assert_eq!(fs::read(new.join("existing.db")).unwrap(), b"current-data");
    }

    #[test]
    fn no_op_when_legacy_dir_missing() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join(legacy_data_dir_name());
        let new = root.path().join(NEW_DIR_NAME);

        let outcome = migrate_legacy_data_dir(&old, &new).unwrap();

        assert!(!outcome.migrated);
        assert!(!new.exists());
    }

    #[test]
    fn wrapper_resolves_the_legacy_sibling() {
        let root = tempfile::tempdir().unwrap();
        let (_old, new) = seed_legacy(root.path());

        let outcome = migrate_app_data_dir(&new).unwrap();

        assert!(outcome.migrated);
        assert!(new.join(DB_FILE_NAME).is_file());
    }

    #[test]
    fn stale_staging_is_redone() {
        let root = tempfile::tempdir().unwrap();
        let (old, new) = seed_legacy(root.path());
        let staging = root.path().join(format!("{NEW_DIR_NAME}.migrating"));
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("partial.tmp"), b"half a copy").unwrap();

        let outcome = migrate_legacy_data_dir(&old, &new).unwrap();

        assert!(outcome.migrated);
        assert!(!staging.exists());
        let db = fs::read(new.join(DB_FILE_NAME)).unwrap();
        assert_eq!(db, b"legacy-db-bytes");
    }

    #[test]
    fn migrates_when_new_holds_only_webview_files() {
        let root = tempfile::tempdir().unwrap();
        let (old, new) = seed_legacy(root.path());
        fs::create_dir_all(new.join("WebKitCache")).unwrap();
        fs::create_dir_all(new.join("storage")).unwrap();
        fs::write(new.join("hsts-storage.sqlite"), b"webview").unwrap();

        let outcome = migrate_legacy_data_dir(&old, &new).unwrap();

        assert!(outcome.migrated);
        assert_eq!(
            fs::read(new.join(DB_FILE_NAME)).unwrap(),
            b"legacy-db-bytes"
        );
        assert!(!old.exists());
        assert_eq!(
            fs::read_dir(root.path()).unwrap().count(),
            1,
            "nothing left aside"
        );
    }

    #[test]
    fn both_databases_present_leaves_both_untouched() {
        let root = tempfile::tempdir().unwrap();
        let (old, new) = seed_legacy(root.path());
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join(DB_FILE_NAME), b"current").unwrap();

        let outcome = migrate_legacy_data_dir(&old, &new).unwrap();

        assert!(!outcome.migrated);
        assert_eq!(fs::read(new.join(DB_FILE_NAME)).unwrap(), b"current");
        assert_eq!(
            fs::read(old.join(legacy_db_file_name())).unwrap(),
            b"legacy-db-bytes"
        );
    }

    #[test]
    fn leftover_notice_shows_until_dismissed() {
        let root = tempfile::tempdir().unwrap();
        let (old, new) = seed_legacy(root.path());
        fs::create_dir_all(&new).unwrap();
        let pw = "correct horse battery";
        let db = Database::create(&Database::path_in(&new), pw).unwrap();
        assert!(!migrate_legacy_data_dir(&old, &new).unwrap().migrated);

        assert_eq!(leftover_notice(&db, &new).unwrap(), Some(old.clone()));

        dismiss_leftover_notice(&db).unwrap();
        dismiss_leftover_notice(&db).unwrap();
        assert_eq!(leftover_notice(&db, &new).unwrap(), None);
        // Still dismissed after a restart, with both directories in place.
        drop(db);
        let db = Database::open(&Database::path_in(&new), pw).unwrap();
        assert_eq!(leftover_notice(&db, &new).unwrap(), None);
        assert!(old.join(legacy_db_file_name()).is_file());
    }

    #[test]
    fn no_leftover_notice_without_a_legacy_dir() {
        let root = tempfile::tempdir().unwrap();
        let new = root.path().join(NEW_DIR_NAME);
        fs::create_dir_all(&new).unwrap();
        let db = Database::create(&Database::path_in(&new), "correct horse battery").unwrap();

        assert_eq!(leftover_notice(&db, &new).unwrap(), None);
    }
}
