//! Backups of the encrypted database file.
//!
//! A backup is a byte-for-byte copy of the SQLCipher file, so it stays
//! encrypted under the same password and opens on any machine. Copies are kept
//! in a `backups/` folder beside the database and named by timestamp. They are
//! ordered by that timestamp, not the whole name: backups made before the
//! rename carry another prefix.
//!
//! Restoring replaces the live database with a copy. The current file is kept
//! as `moneypenny.db.before-restore` so an unwanted restore can be undone by hand.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, NaiveDateTime, SecondsFormat};
use serde::Serialize;

use crate::db::DbError;
use crate::vault::Vault;

/// Folder (inside the app data directory) holding timestamped copies.
pub const BACKUP_DIR: &str = "backups";

/// How many timestamped copies to keep; older ones are deleted after a backup.
pub const KEEP_BACKUPS: usize = 10;

/// A copy of the database file on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BackupFile {
    /// File name only, e.g. `moneypenny-20261121-093000.db`.
    pub name: String,
    /// Absolute path, for display and for the "open folder" hint.
    pub path: String,
    pub bytes: u64,
    /// Last-modified time, RFC 3339 in local time.
    pub modified: String,
}

/// The backup folder for an app data directory.
pub fn dir_in(data_dir: &Path) -> PathBuf {
    data_dir.join(BACKUP_DIR)
}

/// When a backup was taken: the `YYYYMMDD-HHMMSS` ending its name, whatever
/// the prefix (backups made before the rename keep theirs). Files named any
/// other way fall back to their modified time.
fn taken_at(path: &Path) -> NaiveDateTime {
    path.file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.get(s.len().checked_sub(15)?..))
        .and_then(|s| NaiveDateTime::parse_from_str(s, "%Y%m%d-%H%M%S").ok())
        .or_else(|| {
            let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
            Some(DateTime::<Local>::from(modified).naive_local())
        })
        .unwrap_or_default()
}

/// Copy the database into the backups folder, named with the current time.
pub fn backup_now(vault: &mut Vault, data_dir: &Path) -> Result<BackupFile, DbError> {
    backup_at(vault, data_dir, Local::now())
}

/// Copy the database into the backup folder and prune old copies.
///
/// `now` is passed in so tests control the file name; the command layer uses
/// [`backup_now`].
pub fn backup_at(
    vault: &mut Vault,
    data_dir: &Path,
    now: DateTime<Local>,
) -> Result<BackupFile, DbError> {
    let dir = dir_in(data_dir);
    std::fs::create_dir_all(&dir)?;
    let name = format!("moneypenny-{}.db", now.format("%Y%m%d-%H%M%S"));
    let dest = dir.join(&name);
    let bytes = vault.copy_to(&dest)?;
    prune(&dir, KEEP_BACKUPS, &dest)?;
    Ok(BackupFile {
        name,
        path: dest.display().to_string(),
        bytes,
        modified: now.to_rfc3339_opts(SecondsFormat::Secs, true),
    })
}

/// Every backup in the folder, newest first. Missing folder means no backups.
pub fn list(data_dir: &Path) -> Result<Vec<BackupFile>, DbError> {
    let dir = dir_in(data_dir);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("db") {
            continue;
        }
        let meta = entry.metadata()?;
        if !meta.is_file() {
            continue;
        }
        let modified = meta
            .modified()
            .map(|t| {
                let local: DateTime<Local> = t.into();
                local.to_rfc3339_opts(SecondsFormat::Secs, true)
            })
            .unwrap_or_default();
        out.push(BackupFile {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: path.display().to_string(),
            bytes: meta.len(),
            modified,
        });
    }
    out.sort_by_cached_key(|f| std::cmp::Reverse((taken_at(Path::new(&f.path)), f.name.clone())));
    Ok(out)
}

/// Delete all but the newest `keep` copies. Returns how many were removed.
/// `written`, the copy just made, is never deleted and counts towards `keep`.
pub fn prune(dir: &Path, keep: usize, written: &Path) -> Result<usize, DbError> {
    let mut names: Vec<PathBuf> = Vec::new();
    if dir.is_dir() {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path != written && path.extension().and_then(|e| e.to_str()) == Some("db") {
                names.push(path);
            }
        }
    }
    names.sort_by_cached_key(|p| (taken_at(p), p.clone()));
    let mut removed = 0;
    while names.len() + 1 > keep {
        let oldest = names.remove(0);
        std::fs::remove_file(&oldest)?;
        removed += 1;
    }
    Ok(removed)
}

/// Replace the live database with the named copy from the backup folder.
///
/// The name must be a plain file name: paths and `..` are rejected so the UI
/// can only reach the folder MoneyPenny itself manages.
///
/// `backup_password` is the password the backup was made under, if it isn't
/// the current one; without it such a backup fails with `WrongPassword`.
pub fn restore(
    vault: &mut Vault,
    data_dir: &Path,
    name: &str,
    backup_password: Option<&str>,
) -> Result<(), DbError> {
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.starts_with('.')
    {
        return Err(DbError::Invalid {
            field: "file",
            message: "Choose a backup from the list.".to_string(),
        });
    }
    let src = dir_in(data_dir).join(name);
    if !src.is_file() {
        return Err(DbError::NotFound(src));
    }
    vault.replace_with(&src, backup_password)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::{self, AccountInput};
    use crate::db::Database;
    use chrono::TimeZone;
    use tempfile::TempDir;

    const PW: &str = "long enough pw";

    fn setup() -> (TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::new(Database::path_in(dir.path()));
        vault.create(PW).unwrap();
        (dir, vault)
    }

    fn when(day: u32, hour: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 11, day, hour, 0, 0)
            .single()
            .unwrap()
    }

    fn add_account(vault: &mut Vault, name: &str) {
        let db = vault.db().unwrap();
        accounts::create(
            db,
            &AccountInput {
                name: name.to_string(),
                kind: accounts::AccountKind::Transaction,
                institution: None,
                opening_balance: crate::money::Money::from_cents(1_000),
                opening_date: chrono::NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
                bsb: None,
                account_number: None,
                notes: None,
                offset_for: None,
            },
        )
        .unwrap();
    }

    #[test]
    fn backup_writes_an_encrypted_copy() {
        let (dir, mut vault) = setup();
        add_account(&mut vault, "Everyday");
        let file = backup_at(&mut vault, dir.path(), when(21, 9)).unwrap();
        assert_eq!(file.name, "moneypenny-20261121-090000.db");
        assert!(file.bytes > 0);
        let bytes = std::fs::read(&file.path).unwrap();
        assert!(
            !bytes.starts_with(b"SQLite format 3"),
            "the copy must stay encrypted"
        );
        // The vault is still usable after the backup.
        assert_eq!(
            vault.db().unwrap().schema_version().unwrap(),
            crate::db::LATEST_VERSION
        );
    }

    #[test]
    fn backup_is_listed_newest_first() {
        let (dir, mut vault) = setup();
        backup_at(&mut vault, dir.path(), when(20, 9)).unwrap();
        backup_at(&mut vault, dir.path(), when(21, 9)).unwrap();
        let files = list(dir.path()).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].name, "moneypenny-20261121-090000.db");
        assert_eq!(files[1].name, "moneypenny-20261120-090000.db");
    }

    #[test]
    fn list_is_empty_without_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        assert!(list(dir.path()).unwrap().is_empty());
    }

    #[test]
    fn prune_keeps_the_newest() {
        let (dir, mut vault) = setup();
        for day in 1..=12 {
            backup_at(&mut vault, dir.path(), when(day, 9)).unwrap();
        }
        let files = list(dir.path()).unwrap();
        assert_eq!(files.len(), KEEP_BACKUPS);
        assert_eq!(files[0].name, "moneypenny-20261112-090000.db");
        assert_eq!(
            files[KEEP_BACKUPS - 1].name,
            "moneypenny-20261103-090000.db"
        );
    }

    #[test]
    fn restore_brings_back_older_data() {
        let (dir, mut vault) = setup();
        add_account(&mut vault, "Before backup");
        let file = backup_at(&mut vault, dir.path(), when(21, 9)).unwrap();
        add_account(&mut vault, "After backup");
        let names = |v: &Vault| {
            accounts::list(v.db().unwrap(), false)
                .unwrap()
                .into_iter()
                .map(|a| a.name)
                .collect::<Vec<_>>()
        };
        let sorted = |v: &Vault| {
            let mut names = names(v);
            names.sort();
            names
        };
        assert_eq!(sorted(&vault), ["After backup", "Before backup"]);

        restore(&mut vault, dir.path(), &file.name, None).unwrap();
        assert_eq!(sorted(&vault), ["Before backup"]);
        // The vault stays open, and the pre-restore file is kept for recovery.
        assert_eq!(vault.status(), crate::vault::VaultStatus::Unlocked);
        assert!(
            Database::path_in(dir.path())
                .with_extension("before-restore")
                .is_file()
        );
    }

    #[test]
    fn restore_rejects_a_foreign_file() {
        let (dir, mut vault) = setup();
        let junk = dir_in(dir.path());
        std::fs::create_dir_all(&junk).unwrap();
        std::fs::write(
            junk.join("moneypenny-20260101-000000.db"),
            b"not a database",
        )
        .unwrap();
        let err = restore(
            &mut vault,
            dir.path(),
            "moneypenny-20260101-000000.db",
            None,
        )
        .unwrap_err();
        assert!(matches!(err, DbError::WrongPassword | DbError::Sqlite(_)));
        // The live database is untouched.
        assert_eq!(vault.status(), crate::vault::VaultStatus::Unlocked);
        assert!(vault.db().is_ok());
    }

    #[test]
    fn restore_refuses_paths_outside_the_folder() {
        let (dir, mut vault) = setup();
        for name in ["../moneypenny.db", "sub/x.db", "..", ""] {
            let err = restore(&mut vault, dir.path(), name, None).unwrap_err();
            assert!(matches!(err, DbError::Invalid { .. }), "{name} was allowed");
        }
    }

    #[test]
    fn restore_requires_an_unlocked_vault() {
        let (dir, mut vault) = setup();
        let file = backup_at(&mut vault, dir.path(), when(21, 9)).unwrap();
        vault.lock();
        assert!(matches!(
            restore(&mut vault, dir.path(), &file.name, None),
            Err(DbError::Locked)
        ));
    }

    #[test]
    fn a_new_backup_survives_older_ones_with_another_prefix() {
        let (dir, mut vault) = setup();
        let folder = dir_in(dir.path());
        std::fs::create_dir_all(&folder).unwrap();
        let legacy = crate::db::legacy_data::legacy_db_file_name();
        let prefix = legacy.trim_end_matches(".db");
        let old = |day: u32| folder.join(format!("{prefix}-202611{day:02}-090000.db"));
        for day in 11..=20 {
            std::fs::write(old(day), b"old").unwrap();
        }

        let file = backup_at(&mut vault, dir.path(), when(21, 9)).unwrap();
        assert!(Path::new(&file.path).is_file(), "the new backup was pruned");
        let files = list(dir.path()).unwrap();
        assert_eq!(files.len(), KEEP_BACKUPS);
        assert_eq!(files[0].name, file.name);
        assert!(!old(11).exists(), "the oldest goes first");

        // Even with the clock set back, the file just written is kept.
        let early = backup_at(&mut vault, dir.path(), when(2, 9)).unwrap();
        assert!(Path::new(&early.path).is_file());
        assert_eq!(list(dir.path()).unwrap().len(), KEEP_BACKUPS);
    }

    #[test]
    fn backup_and_restore_refuse_while_another_instance_is_open() {
        let (dir, mut a) = setup();
        let older = backup_at(&mut a, dir.path(), when(20, 9)).unwrap();
        let mut b = Vault::new(Database::path_in(dir.path()));
        b.unlock(PW).unwrap();
        add_account(&mut b, "From the other window");
        let has_account = |db: &Database| {
            accounts::list(db, false)
                .unwrap()
                .iter()
                .any(|x| x.name == "From the other window")
        };

        let err = backup_at(&mut a, dir.path(), when(21, 9)).unwrap_err();
        assert!(matches!(err, DbError::Conflict { field: "file", .. }));
        assert_eq!(list(dir.path()).unwrap().len(), 1, "no partial backup");

        let err = restore(&mut a, dir.path(), &older.name, None).unwrap_err();
        assert!(matches!(err, DbError::Conflict { field: "file", .. }));
        assert!(has_account(a.db().unwrap()));
        assert!(has_account(b.db().unwrap()));

        // With the other instance closed, the backup holds its data.
        b.lock();
        let file = backup_at(&mut a, dir.path(), when(21, 10)).unwrap();
        let copy = Database::open(Path::new(&file.path), PW).unwrap();
        assert!(has_account(&copy));
    }

    #[test]
    fn restores_a_backup_made_before_a_password_change() {
        const NEW: &str = "a newer password";
        let (dir, mut vault) = setup();
        add_account(&mut vault, "In the backup");
        let file = backup_at(&mut vault, dir.path(), when(20, 9)).unwrap();
        let original = std::fs::read(&file.path).unwrap();
        vault.change_password(PW, NEW).unwrap();
        add_account(&mut vault, "Added later");
        let names = |v: &Vault| -> Vec<String> {
            let all = accounts::list(v.db().unwrap(), true).unwrap();
            all.into_iter().map(|a| a.name).collect()
        };

        // Neither the current password nor a wrong one opens it, and a failed
        // attempt changes nothing.
        for password in [None, Some("not the password")] {
            let err = restore(&mut vault, dir.path(), &file.name, password).unwrap_err();
            assert!(matches!(err, DbError::WrongPassword), "{err:?}");
            assert_eq!(names(&vault), ["Added later", "In the backup"]);
        }

        restore(&mut vault, dir.path(), &file.name, Some(PW)).unwrap();
        assert_eq!(names(&vault), ["In the backup"]);

        // The restored data opens with the current password only.
        vault.lock();
        assert!(matches!(vault.unlock(PW), Err(DbError::WrongPassword)));
        vault.unlock(NEW).unwrap();
        assert_eq!(names(&vault), ["In the backup"]);
        // The backup itself is untouched.
        assert_eq!(std::fs::read(&file.path).unwrap(), original);
    }
}
