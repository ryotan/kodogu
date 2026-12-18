use suzunari_error::*;
use tauri::{AppHandle, Runtime};
use time::UtcOffset;
use time::macros::format_description;
use tracing::Level;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::time::OffsetTime;

/// The targets that the application's log receives: the application's crate and the mechanism of dependency
/// injection, whose warnings of a duplicate are the only report of one in a release build. A target matches by its
/// prefix.
const TARGETS: &str = "kodogu_lib,kodogu_desktop_injection";

fn filter() -> EnvFilter {
    EnvFilter::new(TARGETS)
}

#[suzunari_error]
#[suzu(context(suffix(Error)))]
pub enum LoggerSetupError {
    #[cfg_attr(not(all(desktop, not(debug_assertions))), allow(dead_code))]
    #[suzu(display("Log directory was not found"))]
    LogDirectoryNotFound { source: tauri::Error },

    #[cfg_attr(not(all(desktop, not(debug_assertions))), allow(dead_code))]
    #[suzu(display("Failed to create the log directory {path:?}"))]
    LogDirectoryCreation { source: std::io::Error, path: std::path::PathBuf },

    #[cfg_attr(not(all(desktop, not(debug_assertions))), allow(dead_code))]
    #[suzu(display("Failed to create the log file"))]
    LogFileCreation { source: std::io::Error },
}

pub fn setup<R: Runtime>(
    #[cfg_attr(not(all(desktop, not(debug_assertions))), allow(unused_variables))] app: &AppHandle<
        R,
    >,
    zone_offset: UtcOffset,
) -> Result<(), LoggerSetupError> {
    let fmt = if cfg!(debug_assertions) {
        format_description!("[hour]:[minute]:[second].[subsecond digits:3]")
    } else {
        format_description!("[year]-[month]-[day] [hour]:[minute]:[second].[subsecond digits:3]")
    };

    #[cfg(all(desktop, not(debug_assertions)))]
    let writer = {
        use std::{fs::File, sync::Mutex};
        use tauri::Manager;
        // The directory does not exist on the first start of the application on a machine.
        let log_dir = app.path().app_log_dir().context(LogDirectoryNotFoundError)?;
        std::fs::create_dir_all(&log_dir)
            .context(LogDirectoryCreationError { path: log_dir.clone() })?;
        let log_file = File::create(log_dir.join("kodogu.log")).context(LogFileCreationError)?;
        Mutex::new(log_file)
    };

    #[cfg(not(all(desktop, not(debug_assertions))))]
    let writer = std::io::stderr;

    tracing_subscriber::fmt()
        .with_max_level(Level::TRACE)
        .with_file(true)
        .with_line_number(true)
        .with_env_filter(filter())
        .with_target(false)
        .with_timer(OffsetTime::new(zone_offset, fmt))
        .with_writer(writer)
        .with_ansi(cfg!(not(all(desktop, not(debug_assertions)))))
        .init();

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use kodogu_desktop_injection::OnDuplicate;
    use kodogu_desktop_tauri_test::pending_app;
    use redb::{Database, backends::InMemoryBackend};

    use super::filter;

    #[derive(Clone, Default)]
    struct Captured(Arc<Mutex<Vec<u8>>>);

    impl Write for Captured {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("buffer").extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// The duplicate of a release build reaches the application's log through its filter: a command name in two
    /// packages, with the start going on. The instances that the two packages provide as well are not reported.
    #[test]
    fn the_log_receives_the_warnings_of_a_duplicate_in_a_release_build() {
        let captured = Captured::default();
        let writer = captured.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_env_filter(filter())
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .finish();

        tracing::subscriber::with_default(subscriber, || {
            let add_foundation = |app: &mut kodogu_desktop_injection::PendingApp<_>| {
                let database = Database::builder()
                    .create_with_backend(InMemoryBackend::new())
                    .expect("in-memory database");
                crate::build(crate::Dependencies {
                    config_store: Arc::new(
                        kodogu_resident_foundation::config::AppConfigStore::new(database)
                            .expect("store"),
                    ),
                    keep_popover_open: false,
                    commands: app.package_commands(),
                });
            };

            let mut app = pending_app(OnDuplicate::KeepFirstAndWarn);
            add_foundation(&mut app);
            add_foundation(&mut app);
            app.build().expect("the start goes on");
        });

        let log = String::from_utf8(captured.0.lock().expect("buffer").clone()).expect("utf-8");
        // One warning for each of the foundation's three commands, and none for the store or the popover.
        assert_eq!(log.matches("WARN").count(), 3, "{log}");
        assert!(log.contains("The command `get_config` is in two packages"), "{log}");
    }
}
