//! The startup of the resident application: builds the resident's instances and hands them to its caller.
//!
//! While the resident runs in the desktop app's process, the desktop app's startup calls [`assemble`]. This crate is
//! the only one that names a tool's part for the resident.

use std::fs::create_dir_all;
use std::path::PathBuf;
use std::sync::Arc;

use redb::Database;
use suzunari_error::*;

use kodogu_resident_foundation::config::{AppConfigStore, ConfigError};

/// What only the host has: the resident reads nothing of the process's environment itself. The directory comes from
/// the application that hosts the resident.
pub struct Environment {
    pub data_dir: PathBuf,
}

/// The assembled resident. Its fields are the instances that the resident owns; the caller keeps it while the
/// resident runs and hands on clones of the instances that its own packages need.
pub struct Resident {
    /// Shared: the desktop app's commands and a tool's part for the resident both hold it.
    pub config_store: Arc<AppConfigStore>,
}

#[suzunari_error]
#[suzu(context(suffix(Error)))]
pub enum AssembleError {
    #[suzu(display("Failed to create data directory {path:?}"))]
    CreateDir { source: std::io::Error, path: PathBuf },
    #[suzu(display("Failed to open or create database at {path:?}"))]
    Database { source: redb::DatabaseError, path: PathBuf },
    #[suzu(display("Failed to load config from database"))]
    Configuration { source: ConfigError },
}

/// Builds the resident in the order that each step needs: the directory, the database, then each package from its
/// dependencies, the foundation first.
pub fn assemble(environment: Environment) -> Result<Resident, AssembleError> {
    let Environment { data_dir } = environment;
    create_dir_all(&data_dir).context(CreateDirError { path: data_dir.clone() })?;

    let db_path = data_dir.join("kodogu.redb");
    // Database::create opens an existing file or creates a new one if absent.
    let db = Database::create(&db_path).context(DatabaseError { path: db_path.clone() })?;
    let foundation = kodogu_resident_foundation::build(kodogu_resident_foundation::Dependencies {
        database: db,
    })
    .context(ConfigurationError {})?;
    // A tool's part for the resident is built here in the same way, from the instances that its `Dependencies` name.

    Ok(Resident { config_store: foundation.config_store })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use kodogu_resident_foundation::config::AppConfig;

    /// What a directory holds, so that a test can assert that a failed start left nothing behind.
    #[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Entry {
        File { name: String, content: Vec<u8> },
        Directory { name: String, entries: usize },
    }

    fn entries(dir: &Path) -> Vec<Entry> {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if path.is_dir() {
                    Entry::Directory { name, entries: fs::read_dir(&path).unwrap().count() }
                } else {
                    Entry::File { name, content: fs::read(&path).unwrap() }
                }
            })
            .collect();
        entries.sort();
        entries
    }

    #[test]
    fn assemble_builds_the_settings_store_in_a_new_directory() {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join("nested");

        let Resident { config_store } =
            assemble(Environment { data_dir: data_dir.clone() }).unwrap();

        // `AppConfig` has no `PartialEq`; its `Debug` output names every field.
        assert_eq!(format!("{:?}", config_store.get()), format!("{:?}", AppConfig::default()));
        assert!(data_dir.join("kodogu.redb").is_file());
    }

    /// A tool is added to the resident by a line that hands its part what it needs. The example is not a tool of
    /// the application, so the line is written here and not in `assemble`.
    #[test]
    fn a_tools_part_receives_the_instance_that_the_startup_built() {
        use example_resident::types::GreetInput;
        use kodogu_resident_foundation::config::domain::Milliseconds;

        let dir = tempfile::tempdir().unwrap();
        let Resident { config_store } =
            assemble(Environment { data_dir: dir.path().to_path_buf() }).unwrap();
        let mut config = config_store.get();
        config.popover.behavior.toggle_debounce_ms = Milliseconds(777);
        config_store.set(config).unwrap();

        let example = example_resident::build(example_resident::Dependencies {
            config_store: Arc::clone(&config_store),
        });

        let output = example.greet.greet(GreetInput { name: "KoDoGu".to_string() });
        assert_eq!(output.message, "Hello after 777 ms, KoDoGu");
    }

    #[test]
    fn assemble_stops_at_the_directory_when_it_cannot_be_created() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a-file");
        fs::write(&file, b"content").unwrap();
        let data_dir = file.join("below-a-file");

        let result = assemble(Environment { data_dir: data_dir.clone() });

        assert!(
            matches!(&result, Err(AssembleError::CreateDir { path, .. }) if *path == data_dir),
            "{:?}",
            result.err()
        );
        assert_eq!(
            entries(dir.path()),
            vec![Entry::File { name: "a-file".to_string(), content: b"content".to_vec() }]
        );
    }

    #[test]
    fn assemble_stops_at_the_database_when_it_cannot_be_opened() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("kodogu.redb");
        fs::create_dir(&db_path).unwrap();

        let result = assemble(Environment { data_dir: dir.path().to_path_buf() });

        assert!(
            matches!(&result, Err(AssembleError::Database { path, .. }) if *path == db_path),
            "{:?}",
            result.err()
        );
        assert_eq!(
            entries(dir.path()),
            vec![Entry::Directory { name: "kodogu.redb".to_string(), entries: 0 }]
        );
    }
}
