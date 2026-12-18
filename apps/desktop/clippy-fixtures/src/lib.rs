//! A call of each method that `clippy.toml` disallows, which Clippy must reject. `tooling/clippy-fixtures/check.ts`
//! lints this crate and compares the rejections with `expected.txt`; the lint of the workspace leaves this crate out.

use tauri::{App, Builder, Context, Manager, Runtime};

pub fn reads_the_managed_state<R: Runtime>(app: &App<R>) -> u8 {
    *app.state::<u8>()
}

pub fn tries_the_managed_state<R: Runtime>(app: &App<R>) -> bool {
    app.try_state::<u8>().is_some()
}

pub fn puts_an_instance_into_the_managed_state<R: Runtime>(app: &App<R>) -> bool {
    app.manage(0_u8)
}

pub fn gives_an_invoke_handler<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.invoke_handler(tauri::generate_handler![])
}

pub fn builds_the_application<R: Runtime>(
    builder: Builder<R>,
    context: Context<R>,
) -> tauri::Result<App<R>> {
    builder.build(context)
}

pub fn runs_the_application<R: Runtime>(
    builder: Builder<R>,
    context: Context<R>,
) -> tauri::Result<()> {
    builder.run(context)
}
