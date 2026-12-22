//! Allows only one running MoneyPenny per app data directory.
//!
//! The first instance holds an exclusive lock on an empty file for as long as
//! it runs. The operating system releases the lock when the process ends,
//! however it ends, so the file staying on disk means nothing by itself.
//!
//! The file sits beside the data directory, not inside it: the pre-rename
//! migration can move or delete that directory, and the lock has to be held
//! before the migration starts.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

/// Proof that this is the only running instance. Keep it until the app exits.
#[derive(Debug)]
pub struct InstanceLock {
    _file: File,
}

impl InstanceLock {
    /// Take the lock for `data_dir`, which need not exist yet. `None` means
    /// another instance holds it; an error means it could not be tried.
    pub fn acquire(data_dir: &Path) -> io::Result<Option<Self>> {
        let path = lock_path(data_dir)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _file: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }
}

/// `<data dir>.lock`, beside the data directory.
fn lock_path(data_dir: &Path) -> io::Result<PathBuf> {
    let mut name: OsString = data_dir
        .file_name()
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "data directory has no file name",
            )
        })?
        .to_os_string();
    name.push(".lock");
    Ok(data_dir.with_file_name(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::legacy_data::{legacy_data_dir_name, legacy_db_file_name, migrate_app_data_dir};
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::time::Duration;

    const DIR_NAME: &str = "com.passivedesign.moneypenny";
    /// Set only for the child process started by the two-process test.
    const CHILD_ENV: &str = "MONEYPENNY_TEST_LOCK_DIR";

    #[test]
    fn lock_excludes_another_process_until_it_ends() {
        if let Some(dir) = std::env::var_os(CHILD_ENV) {
            // The child: hold the lock until killed, or until the parent goes
            // away and closes this pipe.
            let _lock = InstanceLock::acquire(Path::new(&dir))
                .unwrap()
                .expect("the child takes the lock");
            println!("held");
            let _ = io::stdin().read_line(&mut String::new());
            return;
        }

        let root = tempfile::tempdir().unwrap();
        let data_dir = root.path().join(DIR_NAME);
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "instance_lock::tests::lock_excludes_another_process_until_it_ends",
                "--nocapture",
            ])
            .env(CHILD_ENV, &data_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let held = BufReader::new(child.stdout.take().unwrap())
            .lines()
            .map_while(Result::ok)
            .any(|line| line.ends_with("held"));
        assert!(held, "the child never took the lock");
        assert!(InstanceLock::acquire(&data_dir).unwrap().is_none());

        // Killed, as in a crash: the file stays but the lock goes. Windows may
        // take a moment to release it.
        child.kill().unwrap();
        child.wait().unwrap();
        let freed = (0..100).any(|_| {
            let free = InstanceLock::acquire(&data_dir).unwrap().is_some();
            if !free {
                std::thread::sleep(Duration::from_millis(100));
            }
            free
        });
        assert!(freed, "the lock outlived its process");
    }

    #[test]
    fn lock_is_still_held_after_the_migration_replaces_the_data_dir() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join(legacy_data_dir_name());
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join(legacy_db_file_name()), b"synthetic").unwrap();
        let new = root.path().join(DIR_NAME);
        fs::create_dir_all(new.join("WebKitCache")).unwrap();

        let _lock = InstanceLock::acquire(&new)
            .unwrap()
            .expect("first instance");
        assert!(migrate_app_data_dir(&new).unwrap().migrated);

        assert!(InstanceLock::acquire(&new).unwrap().is_none());
    }

    #[test]
    fn unusable_lock_file_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let data_dir = root.path().join(DIR_NAME);
        fs::create_dir(root.path().join(format!("{DIR_NAME}.lock"))).unwrap();

        assert!(InstanceLock::acquire(&data_dir).is_err());
    }
}
