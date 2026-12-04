use serde::Serialize;
use suzunari_error::StackReport;
use tauri::State;

use kodogu_resident_foundation::config::{AppConfig, ConfigError};

use super::ConfigStore;

// =============================================================================
// Command error type
// =============================================================================

/// Serializable error type returned from Tauri commands.
///
/// Serializes as a plain JSON string so callers can display the message directly.
/// Using a newtype instead of `String` makes the intent explicit at the call site.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct CommandError(String);

impl From<ConfigError> for CommandError {
    fn from(e: ConfigError) -> Self {
        Self(StackReport::from(e).to_string())
    }
}

// =============================================================================
// Tauri commands
// =============================================================================

/// Returns the current application configuration.
///
/// Async so Tauri runs this on the tokio thread pool instead of the main thread,
/// keeping the UI responsive even if `RwLock::read()` briefly contends.
#[kodogu_desktop_injection::command]
pub async fn get_config(state: State<'_, ConfigStore>) -> Result<AppConfig, CommandError> {
    Ok(state.0.get())
}

/// Persists the given configuration and updates the in-memory cache.
///
/// Async so Tauri runs this on the tokio thread pool, keeping the main thread
/// free even though `begin_write()` may block synchronously.
#[kodogu_desktop_injection::command]
pub async fn set_config(
    state: State<'_, ConfigStore>,
    config: AppConfig,
) -> Result<(), CommandError> {
    state.0.set(config).map_err(CommandError::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use kodogu_desktop_injection::{OnDuplicate, Package};
    use kodogu_desktop_tauri_test::{invoke, pending_app};
    use kodogu_resident_foundation::config::AppConfigStore;
    use kodogu_resident_foundation::config::domain::{LogicalPixel, Milliseconds};
    use redb::{Database, backends::InMemoryBackend};
    use serde_json::json;
    use tauri::test::MockRuntime;
    use tauri::{App, WebviewWindow, WebviewWindowBuilder};

    fn in_memory_db() -> Database {
        Database::builder()
            .create_with_backend(InMemoryBackend::new())
            .expect("in-memory database")
    }

    /// The application with the two commands, which receive `store`, and its window, from which the WebView calls
    /// them.
    fn app_with_store(store: AppConfigStore) -> (App<MockRuntime>, WebviewWindow<MockRuntime>) {
        let app = pending_app(OnDuplicate::Reject)
            .add_package(
                Package::new(kodogu_desktop_injection::generate_commands![get_config, set_config])
                    .provide(ConfigStore(Arc::new(store))),
            )
            .build()
            .expect("build");
        let webview = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("webview");
        (app, webview)
    }

    fn get(webview: &WebviewWindow<MockRuntime>) -> AppConfig {
        serde_json::from_value(invoke(webview, "get_config", json!({})).unwrap()).unwrap()
    }

    fn set(webview: &WebviewWindow<MockRuntime>, config: AppConfig) {
        assert_eq!(
            invoke(webview, "set_config", json!({ "config": config })),
            Ok(serde_json::Value::Null)
        );
    }

    // -------------------------------------------------------------------------
    // get_config
    // -------------------------------------------------------------------------

    #[test]
    fn get_config_returns_default_config() {
        let (_app, webview) = app_with_store(AppConfigStore::new(in_memory_db()).expect("store"));
        let config = get(&webview);
        assert_eq!(config.popover.behavior.toggle_debounce_ms, Milliseconds(300));
        assert_eq!(config.popover.layout.initial_width, LogicalPixel(480.0));
    }

    #[test]
    fn get_config_returns_persisted_value() {
        let store = AppConfigStore::new(in_memory_db()).expect("store");
        let mut config = store.get();
        config.popover.behavior.toggle_debounce_ms = Milliseconds(999);
        store.set(config).expect("set");

        let (_app, webview) = app_with_store(store);
        assert_eq!(get(&webview).popover.behavior.toggle_debounce_ms, Milliseconds(999));
    }

    // -------------------------------------------------------------------------
    // set_config
    // -------------------------------------------------------------------------

    #[test]
    fn set_config_persists_zero_value() {
        let (_app, webview) = app_with_store(AppConfigStore::new(in_memory_db()).expect("store"));
        let mut config = AppConfig::default();
        config.popover.behavior.toggle_debounce_ms = Milliseconds(0);
        set(&webview, config);
        assert_eq!(get(&webview).popover.behavior.toggle_debounce_ms, Milliseconds(0));
    }

    #[test]
    fn set_config_persists_custom_value() {
        let (_app, webview) = app_with_store(AppConfigStore::new(in_memory_db()).expect("store"));
        let mut config = AppConfig::default();
        config.popover.behavior.toggle_debounce_ms = Milliseconds(500);
        set(&webview, config);
        assert_eq!(get(&webview).popover.behavior.toggle_debounce_ms, Milliseconds(500));
    }
}
