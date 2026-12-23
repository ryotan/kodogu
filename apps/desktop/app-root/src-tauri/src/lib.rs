#[cfg(desktop)]
use kodogu_desktop_foundation::Popover;
use kodogu_desktop_foundation::init;
use kodogu_desktop_injection::{OnDuplicate, PendingApp};
#[cfg(desktop)]
use kodogu_resident::Resident;
use suzunari_error::*;
use tauri::{AppHandle, Manager, RunEvent, Runtime};
use time::UtcOffset;

#[suzunari_error]
#[suzu(context(suffix(Error)))]
pub enum RunError {
    #[suzu(display("Tauri application failed to start"))]
    TauriRun { source: tauri::Error },
    #[suzu(display("Failed to setup logger"))]
    LoggerSetup { source: init::logger::LoggerSetupError },
    #[suzu(display("Failed to setup deep link"))]
    DeepLinkSetup { source: init::deep_link::DeepLinkSetupError },
    #[suzu(display("Failed to resolve app local data directory"))]
    AppLocalDataDir { source: tauri::Error },
    #[suzu(display("Failed to build the resident"))]
    ResidentAssemble { source: kodogu_resident::AssembleError },
    #[suzu(display("Failed to build the application with the packages"))]
    Build { source: kodogu_desktop_injection::BuildError },
    #[suzu(display("Failed to setup menu item"))]
    MenuSetup { source: init::menu::MenuSetupError },
}

/// What only the host has: the startup reads nothing of the process's environment itself, so that a test starts the
/// application with an environment of its own. `run` takes it from the operating system and from Tauri.
pub struct Environment {
    /// The directory of the application's data, which the resident's store is in.
    pub data_dir: std::path::PathBuf,
    /// The offset of the local time, in which the log writes its times.
    pub zone_offset: UtcOffset,
    /// Whether the popover stays shown when it loses the focus: `KODOGU_POPOVER_KEEP_OPEN=1`, for inspecting it with
    /// the development tools.
    pub keep_popover_open: bool,
}

/// The assembled backend of the desktop app: what the startup keeps while the application runs.
pub struct DesktopBackend {
    /// Owns the resident's instances while the resident runs in this process. The parts that use one hold a clone.
    #[cfg(desktop)]
    _resident: Resident,
    #[cfg(desktop)]
    popover: std::sync::Arc<Popover>,
}

/// The plugins of the application, added in `start` only, before anything that uses them.
fn with_plugins<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    let builder = builder
        .plugin(tauri_plugin_window_state::Builder::new().with_denylist(&["popover"]).build());
    #[cfg(desktop)]
    let builder = builder.plugin(init::single_instance::plugin());
    builder
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_opener::init())
}

/// Starts the program up to the point where it runs, from a builder of any runtime: `run` gives Tauri's, a test the
/// mock runtime's. It adds the plugins and makes the pending application, takes the environment from the host through
/// `environment`, and sets up the log, the deep links, the program (`assemble`), the policy of the app on macOS and
/// the menu. No window exists yet, and an error is returned to the caller. The tray needs the running event loop and
/// is made in `on_event`.
pub fn start<R: Runtime>(
    builder: tauri::Builder<R>,
    context: tauri::Context<R>,
    on_duplicate: OnDuplicate,
    environment: impl FnOnce(&AppHandle<R>) -> Result<Environment, RunError>,
) -> Result<(tauri::App<R>, DesktopBackend), RunError> {
    let app =
        PendingApp::new(with_plugins(builder), context, on_duplicate).context(TauriRunError)?;
    let environment = environment(app.handle())?;
    init::logger::setup(app.handle(), environment.zone_offset).context(LoggerSetupError)?;
    init::deep_link::setup(app.handle()).context(DeepLinkSetupError)?;

    #[cfg_attr(not(desktop), allow(unused_mut))]
    let (mut app, backend) = assemble(app, environment)?;

    // On the application, not on its handle: the event loop applies this policy when it starts, and would replace a
    // policy set on the running `NSApplication` before that.
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    #[cfg(desktop)]
    init::menu::setup(&mut app).context(MenuSetupError)?;
    Ok((app, backend))
}

/// Builds the program in the pending application: the resident's instances, then each package from what it needs,
/// added to the application, which is built and checks the packages' commands.
fn assemble<R: Runtime>(
    #[cfg_attr(not(desktop), allow(unused_mut))] mut app: PendingApp<R>,
    #[cfg_attr(not(desktop), allow(unused_variables))] environment: Environment,
) -> Result<(tauri::App<R>, DesktopBackend), RunError> {
    #[cfg(desktop)]
    {
        // The resident runs in this process: its startup builds its instances, and this startup hands on those
        // that a package of the desktop app needs, which its `Dependencies` require.
        let resident = kodogu_resident::assemble(kodogu_resident::Environment {
            data_dir: environment.data_dir,
        })
        .context(ResidentAssembleError)?;

        // Each package is built from its dependencies, among them its commands in the application; a tool is built
        // in the same way. Building the application puts the packages' instances into it and checks their commands.
        let foundation =
            kodogu_desktop_foundation::build(kodogu_desktop_foundation::Dependencies {
                config_store: std::sync::Arc::clone(&resident.config_store),
                keep_popover_open: environment.keep_popover_open,
                commands: app.package_commands(),
            });
        let app = app.build().context(BuildError)?;
        Ok((app, DesktopBackend { _resident: resident, popover: foundation.popover }))
    }
    #[cfg(not(desktop))]
    {
        let app = app.build().context(BuildError)?;
        Ok((app, DesktopBackend {}))
    }
}

/// What the running application does on an event of Tauri. On `Ready` the event loop runs and the windows of the
/// configuration exist: the tray is made, which needs the running loop, and the popover is wired to its window. The
/// application has no other way to be used than its tray, so it ends when the tray cannot be made.
pub fn on_event<R: Runtime>(backend: &DesktopBackend, handle: &AppHandle<R>, event: &RunEvent) {
    if let RunEvent::Ready = event {
        #[cfg(desktop)]
        {
            if let Err(e) = init::tray::setup(handle, &backend.popover) {
                tracing::error!("Failed to setup tray icon, so the application ends: {e}");
                handle.exit(1);
                return;
            }
            backend.popover.wire_window(handle);
        }
        #[cfg(not(desktop))]
        let _ = (handle, backend);
    }
}

/// Connects the program to the host: Tauri's runtime, the configuration of the application, and what only the host
/// has. The rest is in `start` and `on_event`, which a test runs on the mock runtime.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> Result<(), RunError> {
    let (app, backend) = start(
        tauri::Builder::default(),
        tauri::generate_context!(),
        OnDuplicate::of_this_build(),
        |handle| {
            Ok(Environment {
                data_dir: handle.path().app_local_data_dir().context(AppLocalDataDirError)?,
                zone_offset: UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC),
                keep_popover_open: std::env::var("KODOGU_POPOVER_KEEP_OPEN")
                    .is_ok_and(|v| v == "1"),
            })
        },
    )?;
    app.run(move |handle, event| on_event(&backend, handle, &event));
    Ok(())
}

#[cfg(all(test, desktop))]
mod assembling {
    //! The startup assembles the application on Tauri's mock runtime with an environment of the test's: the same
    //! `assemble` that `start` calls, without what is set once for the process, such as the log, or what needs the
    //! main thread, such as the menu.

    use std::fs;

    use kodogu_desktop_injection::OnDuplicate;
    use kodogu_desktop_tauri_test::{invoke, pending_app};
    use kodogu_resident_foundation::config::domain::Milliseconds;
    use serde_json::json;

    use super::*;

    fn environment(data_dir: std::path::PathBuf) -> Environment {
        Environment { data_dir, zone_offset: UtcOffset::UTC, keep_popover_open: false }
    }

    #[test]
    fn the_startup_assembles_an_application_whose_commands_answer_before_any_window_exists() {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join("data");

        let (app, backend) =
            assemble(pending_app(OnDuplicate::Reject), environment(data_dir.clone())).unwrap();

        assert_eq!(app.webview_windows().len(), 0);
        assert!(data_dir.join("kodogu.redb").is_file());
        // A command of the foundation answers with what the resident's store holds: the instances that the startup
        // built reached the command through the foundation's package. A value other than the default, so that a
        // second store with the default settings does not pass.
        let mut settings = backend._resident.config_store.get();
        settings.popover.behavior.toggle_debounce_ms = Milliseconds(777);
        backend._resident.config_store.set(settings.clone()).unwrap();
        let webview = tauri::WebviewWindowBuilder::new(&app, "test", Default::default())
            .build()
            .unwrap();
        assert_eq!(
            invoke(&webview, "get_config", json!({})),
            Ok(serde_json::to_value(settings).unwrap())
        );
    }

    #[test]
    fn the_startup_stops_with_the_resident_when_its_data_directory_cannot_be_created() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a-file");
        fs::write(&file, b"content").unwrap();

        let result = assemble(pending_app(OnDuplicate::Reject), environment(file.join("below")));

        assert!(matches!(result, Err(RunError::ResidentAssemble { .. })), "{:?}", result.err());
    }
}

#[cfg(test)]
mod tests {
    //! How this startup takes a tool in, shown with the example of a tool: one call of the tool's build with what its
    //! command receives and its commands in the application.

    use std::sync::Arc;

    use example_desktop::types::{Greet, GreetInput, GreetOutput};
    use kodogu_desktop_injection::OnDuplicate;
    use kodogu_desktop_tauri_test::{Rejection, invoke, pending_app};
    use serde_json::{Value, json};
    use tauri::test::MockRuntime;

    struct Echo;

    impl Greet for Echo {
        fn greet(&self, input: GreetInput) -> GreetOutput {
            GreetOutput { message: format!("echo {}", input.name) }
        }
    }

    fn greet(app: &tauri::App<MockRuntime>) -> Result<Value, Rejection> {
        let webview = tauri::WebviewWindowBuilder::new(app, "test", Default::default())
            .build()
            .unwrap();
        invoke(&webview, "greet_with_the_example", json!({"name": "KoDoGu"}))
    }

    #[test]
    fn a_tools_command_receives_what_the_startup_handed_over() {
        let mut app = pending_app(OnDuplicate::Reject);
        example_desktop::build(example_desktop::Dependencies {
            greet: Arc::new(Echo),
            commands: app.package_commands(),
        });
        let app = app.build().unwrap();

        assert_eq!(greet(&app), Ok(json!("echo KoDoGu")));
    }

    /// A tool that the startup does not take in has no command in the application. Its command cannot be in the
    /// application without what it receives, because both are in the one package that its build makes.
    #[test]
    fn a_tool_that_was_not_taken_in_has_no_command() {
        let app = pending_app(OnDuplicate::Reject).build().unwrap();

        assert_eq!(greet(&app), Err(Rejection::NotFound));
    }
}
