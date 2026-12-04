use suzunari_error::*;
use tauri::image::Image;
use tauri::menu::{Menu, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Runtime};

use std::sync::Arc;

use super::popover::Popover;

#[suzunari_error]
#[suzu(context(suffix(Error)))]
pub enum TraySetupError {
    #[suzu(display("Failed to load tray icon resource"))]
    IconLoad { source: tauri::Error },
    #[suzu(display("Failed to add quit menu item"))]
    AddQuitMenu { source: tauri::Error },
    #[suzu(display("Failed to add menu item"))]
    AddMenu { source: tauri::Error },
    #[suzu(display("Failed to build tray icon"))]
    BuildIcon { source: tauri::Error },
}

/// The ID of the application's one tray icon, by which `AppHandle::tray_by_id` finds it.
pub const TRAY_ID: &str = "kodogu";

/// A left click on the icon toggles `popover`.
///
/// The popover is had only by adding the foundation to the pending application, so the tray cannot be set up without
/// it:
///
/// ```compile_fail
/// # fn assemble<R: tauri::Runtime>(app: &tauri::App<R>) {
/// let tray = kodogu_desktop_foundation::init::tray::setup(app.handle());
/// # }
/// ```
///
/// Nor can the popover be taken from the foundation without adding it:
///
/// ```compile_fail
/// # fn assemble<R: tauri::Runtime>(foundation: kodogu_desktop_foundation::Foundation<R>) {
/// let kodogu_desktop_foundation::Foundation { popover, .. } = foundation;
/// # }
/// ```
///
/// ```no_run
/// # fn assemble<R: tauri::Runtime>(
/// #     app: kodogu_desktop_injection::PendingApp<R>,
/// #     foundation: kodogu_desktop_foundation::Foundation<R>,
/// # ) -> Result<(), Box<dyn std::error::Error>> {
/// let (app, popover) = foundation.add_to(app);
/// let app = app.build()?;
/// let tray = kodogu_desktop_foundation::init::tray::setup(app.handle(), &popover)?;
/// # Ok(())
/// # }
/// ```
pub fn setup<R: Runtime>(
    app: &AppHandle<R>,
    popover: &Arc<Popover>,
) -> Result<TrayIcon<R>, TraySetupError> {
    let popover = Arc::clone(popover);
    let icon =
        Image::from_bytes(include_bytes!("../../icons/tray-icon.png")).context(IconLoadError)?;

    let quit = PredefinedMenuItem::quit(app, Some("Quit KoDoGu")).context(AddQuitMenuError)?;
    let menu = Menu::with_items(app, &[&quit]).context(AddMenuError)?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .icon_as_template(true)
        .tooltip("KoDoGu")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(move |tray_handle, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                popover.toggle(tray_handle.app_handle(), rect);
            }
        })
        .build(app)
        .context(BuildIconError)
}
