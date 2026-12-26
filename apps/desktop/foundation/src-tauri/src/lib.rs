//! The foundation of the desktop app on the Rust side: what the application manages itself, and what the Tauri
//! crates of the tools may use. It names no tool.

mod config;
pub mod init;

use std::sync::Arc;

use kodogu_resident_foundation::config::AppConfigStore;
use tauri::Runtime;

use kodogu_desktop_injection::PackageCommands;

pub use crate::init::popover::Popover;

/// What the foundation needs from the desktop app's startup. A startup that does not hand over every field does not
/// compile.
pub struct Dependencies<'a, R: Runtime> {
    pub config_store: Arc<AppConfigStore>,
    /// Whether the popover stays shown when it loses the focus, for inspecting it with the development tools. The
    /// startup takes it from the host, such as an environment variable.
    pub keep_popover_open: bool,
    /// The foundation's commands in the application: `build` adds them and provides what they receive.
    pub commands: PackageCommands<'a, R>,
}

/// What the foundation gives to its startup.
pub struct Foundation {
    /// The popover that the foundation's command receives. The tray shows and hides it once the application is built.
    pub popover: Arc<Popover>,
}

/// Builds the foundation from its dependencies.
///
/// A startup that leaves out a dependency, here the settings store, does not compile:
///
/// ```compile_fail
/// # fn assemble<R: tauri::Runtime>(
/// #     app: &mut kodogu_desktop_injection::PendingApp<R>,
/// # ) -> kodogu_desktop_foundation::Foundation {
/// kodogu_desktop_foundation::build(kodogu_desktop_foundation::Dependencies {
///     keep_popover_open: false,
///     commands: app.package_commands(),
/// })
/// # }
/// ```
///
/// With every dependency it does:
///
/// ```no_run
/// # use std::sync::Arc;
/// # use kodogu_resident_foundation::config::AppConfigStore;
/// # fn assemble<R: tauri::Runtime>(
/// #     app: &mut kodogu_desktop_injection::PendingApp<R>,
/// #     config_store: Arc<AppConfigStore>,
/// # ) -> kodogu_desktop_foundation::Foundation {
/// kodogu_desktop_foundation::build(kodogu_desktop_foundation::Dependencies {
///     config_store,
///     keep_popover_open: false,
///     commands: app.package_commands(),
/// })
/// # }
/// ```
pub fn build<R: Runtime>(dependencies: Dependencies<'_, R>) -> Foundation {
    let Dependencies { config_store, keep_popover_open, mut commands } = dependencies;
    let popover = Arc::new(Popover::new(keep_popover_open));
    commands
        .add(kodogu_desktop_injection::generate_commands![
            init::popover::resize_popover,
            config::commands::get_config,
            config::commands::set_config,
        ])
        .provide(config_store)
        .provide(Arc::clone(&popover));
    Foundation { popover }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kodogu_desktop_injection::{BuildError, InstanceType, OnDuplicate, PendingApp};
    use kodogu_desktop_tauri_test::{invoke, pending_app};
    use kodogu_resident_foundation::config::AppConfig;
    use kodogu_resident_foundation::config::domain::Milliseconds;
    use redb::{Database, backends::InMemoryBackend};
    use serde_json::{Value, json};

    fn config_store() -> Arc<AppConfigStore> {
        let database = Database::builder().create_with_backend(InMemoryBackend::new()).unwrap();
        Arc::new(AppConfigStore::new(database).unwrap())
    }

    fn dependencies<R: Runtime>(app: &mut PendingApp<R>) -> Dependencies<'_, R> {
        Dependencies {
            config_store: config_store(),
            keep_popover_open: false,
            commands: app.package_commands(),
        }
    }

    macro_rules! a_missing_instance_is_named_when_the_application_is_built {
        ($($case:ident: $command:path => $name:literal, $instance:ty;)*) => {$(
            #[test]
            fn $case() {
                // The commands in a package without what they receive.
                let mut app = pending_app(OnDuplicate::KeepFirstAndWarn);
                app.package_commands().add(kodogu_desktop_injection::generate_commands![$command]);

                let error = app.build().map(|_| ()).unwrap_err();

                assert!(
                    matches!(
                        error,
                        BuildError::MissingInstance { command, instance, .. }
                            if command == $name && instance == InstanceType::of::<$instance>()
                    ),
                    "{error}"
                );
            }
        )*};
    }

    a_missing_instance_is_named_when_the_application_is_built! {
        the_settings_store: config::commands::get_config => "get_config", Arc<AppConfigStore>;
        the_popover: init::popover::resize_popover => "resize_popover", Arc<Popover>;
    }

    #[test]
    fn the_popover_stays_open_on_focus_loss_as_the_startup_says() {
        let keeps = |keep_popover_open| {
            let mut app = pending_app(OnDuplicate::Reject);
            let foundation = build(Dependencies {
                config_store: config_store(),
                keep_popover_open,
                commands: app.package_commands(),
            });
            foundation.popover.keeps_open()
        };

        assert_eq!((keeps(true), keeps(false)), (true, false));
    }

    #[test]
    fn each_command_receives_what_the_package_provides() {
        let mut app = pending_app(OnDuplicate::Reject);
        build(dependencies(&mut app));
        let app = app.build().unwrap();

        let webview = tauri::WebviewWindowBuilder::new(&app, "test", Default::default())
            .build()
            .unwrap();
        let mut changed = AppConfig::default();
        changed.popover.behavior.toggle_debounce_ms = Milliseconds(999);
        assert_eq!(
            (
                invoke(&webview, "resize_popover", json!({"width": 320.0, "height": 200.0})),
                invoke(&webview, "get_config", json!({})),
                invoke(&webview, "set_config", json!({ "config": changed })),
                invoke(&webview, "get_config", json!({})),
            ),
            (
                Ok(Value::Null),
                Ok(serde_json::to_value(AppConfig::default()).unwrap()),
                Ok(Value::Null),
                Ok(serde_json::to_value(&changed).unwrap()),
            )
        );
    }

    #[test]
    fn the_start_stops_at_a_second_foundation_in_a_build_for_development() {
        let mut app = pending_app(OnDuplicate::Reject);
        build(dependencies(&mut app));
        build(dependencies(&mut app));

        let error = app.build().map(|_| ()).unwrap_err();

        assert!(
            matches!(error, BuildError::DuplicateCommand { name, .. } if name == "resize_popover"),
            "{error}"
        );
    }

    /// Another package that shares the resident's store provides it as well, under the same type.
    #[test]
    fn another_package_provides_the_store_that_it_shares_with_the_foundation() {
        let config_store = config_store();
        let mut app = pending_app(OnDuplicate::Reject);
        app.package_commands().provide(Arc::clone(&config_store));
        build(Dependencies {
            config_store,
            keep_popover_open: false,
            commands: app.package_commands(),
        });

        assert!(app.build().is_ok());
    }
}
