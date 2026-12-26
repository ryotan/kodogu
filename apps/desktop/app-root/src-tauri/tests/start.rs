//! The application starts on Tauri's mock runtime as `run` starts it on Tauri's: the plugins, the log, `assemble`,
//! the policy of the app and the menu, then the event that tells that the loop runs, on which the tray is made.
//!
//! The menu and the tray need the main thread, which the test harness does not give its tests, so this file is its
//! own `main` (`harness = false` in `Cargo.toml`). The plugins reach the host: the single-instance plugin opens a
//! socket named after the application's identifier, and the HTTP plugin a file in the user's cache. So the test runs
//! the start in a child process of its own, with an identifier of its own and a temporary home directory, and checks
//! that the child reached its end: the single-instance plugin ends a second instance with the exit code 0.
//!
//! On macOS only. On Linux the mock runtime does not initialize GTK, which the menu needs, and on Windows the tests
//! of the crates that depend on Tauri do not run in CI. The start on every system is left to the end-to-end test.

#[cfg(target_os = "macos")]
mod on_macos {
    use std::env;
    use std::path::PathBuf;
    use std::process::Command;

    use kodogu_desktop_foundation::init::tray::TRAY_ID;
    use kodogu_desktop_injection::OnDuplicate;
    use kodogu_desktop_tauri_test::invoke;
    use kodogu_lib::{Environment, on_event, start};
    use serde_json::json;
    use tauri::test::{mock_builder, mock_context, noop_assets};
    use tauri::{AppHandle, Manager, RunEvent, Runtime};
    use time::UtcOffset;

    const CHILD: &str = "KODOGU_START_TEST_CHILD";
    const STARTED: &str = "the application started";

    pub fn main() {
        if env::var_os(CHILD).is_some() { child() } else { parent() }
    }

    // The single-instance plugin's socket for an identifier, as the plugin names it on macOS.
    fn socket_of(identifier: &str) -> PathBuf {
        PathBuf::from(format!("/tmp/{}_si.sock", identifier.replace(['.', '-'], "_")))
    }

    fn identifier_of(pid: u32) -> String {
        format!("dev.kodogu.test.start.{pid}")
    }

    /// Runs what the plugins leave in the host when the application ends, such as the single-instance socket, also
    /// when an assertion fails.
    struct CleanUp<R: Runtime>(AppHandle<R>);

    impl<R: Runtime> Drop for CleanUp<R> {
        fn drop(&mut self) {
            self.0.cleanup_before_exit();
        }
    }

    fn parent() {
        let home = tempfile::tempdir().unwrap();
        let child = Command::new(env::current_exe().unwrap())
            .env(CHILD, "1")
            .env("HOME", home.path())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let socket = socket_of(&identifier_of(child.id()));
        let output = child.wait_with_output().unwrap();
        // The child removes its socket when it ends; this covers a child that stopped before it could.
        let _ = std::fs::remove_file(socket);

        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains(STARTED),
            "the child did not start the application\n{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        println!("{STARTED}");
    }

    fn child() {
        let home = PathBuf::from(env::var_os("HOME").unwrap());
        let data_dir = home.join("data");
        let mut context = mock_context(noop_assets());
        context.config_mut().identifier = identifier_of(std::process::id());

        let (app, backend) = start(mock_builder(), context, OnDuplicate::Reject, |_| {
            Ok(Environment {
                data_dir: data_dir.clone(),
                zone_offset: UtcOffset::UTC,
                keep_popover_open: false,
            })
        })
        .unwrap();
        let _clean_up = CleanUp(app.handle().clone());

        assert_eq!(app.webview_windows().len(), 0, "no window exists before the application runs");
        assert!(app.menu().is_some(), "the menu is set");
        assert!(
            data_dir.join("kodogu.redb").is_file(),
            "the resident's store is in the given directory"
        );
        assert!(app.tray_by_id(TRAY_ID).is_none(), "the tray waits for the running loop");

        // The popover's window is one of the configuration's, which exist when the loop runs.
        let popover = tauri::WebviewWindowBuilder::new(&app, "popover", Default::default())
            .build()
            .unwrap();
        on_event(&backend, app.handle(), &RunEvent::Ready);

        assert!(app.tray_by_id(TRAY_ID).is_some(), "the tray exists once the loop runs");
        assert_eq!(
            invoke(&popover, "get_config", json!({})).map(|config| config.is_object()),
            Ok(true)
        );
        println!("{STARTED}");
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    on_macos::main();
    #[cfg(not(target_os = "macos"))]
    println!("the start is tested on macOS only");
}
