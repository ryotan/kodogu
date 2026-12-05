//! Makes the pending application of a test on Tauri's mock runtime, and calls a command of the desktop app through
//! the invoke path of that runtime.
//!
//! The tests of the desktop app's crates take this crate as a development dependency only, so that the request that
//! Tauri's test API needs is written in one place and nothing is added to a crate of the application for tests.

use kodogu_desktop_injection::{OnDuplicate, PendingApp};
use serde_json::Value;
use tauri::WebviewWindow;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;

/// The pending application on the mock runtime, without windows, to which a test adds the packages it needs.
pub fn pending_app(on_duplicate: OnDuplicate) -> PendingApp<MockRuntime> {
    PendingApp::new(mock_builder(), mock_context(noop_assets()), on_duplicate)
        .expect("the mock runtime builds an application")
}

/// Why the invoke path did not return a command's value.
#[derive(Debug, PartialEq)]
pub enum Rejection {
    /// No command of that name is in the application: not added, or the application not built yet.
    NotFound,
    /// The command was found and rejected the call with this value: its own error, or arguments it could not take.
    Rejected(Value),
}

/// Invokes `command` with `arguments` from `webview`, as the WebView's `invoke` would.
pub fn invoke(
    webview: &WebviewWindow<MockRuntime>,
    command: &str,
    arguments: Value,
) -> Result<Value, Rejection> {
    let request = InvokeRequest {
        cmd: command.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: origin().parse().expect("the origin of the mock runtime is a URL"),
        body: InvokeBody::Json(arguments),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    get_ipc_response(webview, request)
        .map(|body| body.deserialize().expect("a command's value is JSON"))
        .map_err(|error| rejection(command, error))
}

// Tauri answers a command that no invoke handler took with this text, and gives no other sign of it.
fn rejection(command: &str, error: Value) -> Rejection {
    if error == Value::String(format!("Command {command} not found")) {
        Rejection::NotFound
    } else {
        Rejection::Rejected(error)
    }
}

// The origin from which the WebView of each platform calls; the invoke path rejects a request from another.
fn origin() -> &'static str {
    if cfg!(any(windows, target_os = "android")) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    }
}
