use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use suzunari_error::*;
use tauri::{
    AppHandle, LogicalSize, Manager, Rect, Runtime, State, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};

#[cfg(test)]
mod fake_window;
#[cfg(target_os = "macos")]
mod macos;
mod window;

#[cfg(target_os = "macos")]
use window::MonitorGeometry;
use window::PopoverWindow;

/// Window label used in tauri.conf.json to identify the popover window.
const POPOVER_LABEL: &str = "popover";
/// Minimum interval between accepted toggle calls (prevents double-click race).
const TOGGLE_DEBOUNCE: Duration = Duration::from_millis(300);
/// Fallback max height (logical px) used on platforms where dynamic max_height is not implemented.
const FALLBACK_MAX_HEIGHT: f64 = 600.0;

#[suzunari_error]
#[suzu(context(suffix(Error)))]
pub enum PopoverError {
    #[suzu(display("Popover window config not found in tauri.conf.json (label: {label})"))]
    ConfigNotFound { label: String },
    #[suzu(transparent)]
    Tauri { source: tauri::Error },
}

/// The popover of the tray. The tray's click handler, the listeners of its window and the command `resize_popover`
/// share one popover as an `Arc<Popover>`; it is not `Clone`, so that a second popover cannot be made by mistake.
pub struct Popover {
    /// Whether to keep the popover open on focus loss, for inspecting it with the development tools. The startup
    /// gives it through the foundation's `Dependencies`.
    keep_open: bool,
    /// Whether the window event listener has been registered on the popover window.
    /// Reset to `false` when the window is re-created (see `toggle_inner`'s `None` branch).
    listener_registered: AtomicBool,
    /// Maximum logical height the popover window may occupy.
    /// Updated on macOS by monitoring window position and monitor geometry.
    /// On other platforms, stays at FALLBACK_MAX_HEIGHT.
    max_height: Mutex<f64>,
    /// Timestamp of the last accepted toggle call.
    /// `None` = never toggled (first call always passes through).
    last_toggle: Mutex<Option<Instant>>,
}

/// Tauri command: JS calls this to resize the popover window.
/// The actual height is capped at the current `max_height` of the popover.
#[kodogu_desktop_injection::command]
pub fn resize_popover<R: Runtime>(
    app: AppHandle<R>,
    popover: State<'_, Arc<Popover>>,
    width: f64,
    height: f64,
) {
    match app.get_webview_window(POPOVER_LABEL) {
        Some(window) => popover.resize(&window, width, height),
        None => tracing::trace!("[resize_popover] popover window not found, skipping resize"),
    }
}

impl Popover {
    pub(crate) fn new(keep_open: bool) -> Self {
        Self {
            keep_open,
            listener_registered: AtomicBool::new(false),
            max_height: Mutex::new(FALLBACK_MAX_HEIGHT),
            last_toggle: Mutex::new(None),
        }
    }

    /// For the foundation's tests, which check that its build gives the popover what the startup says.
    #[cfg(test)]
    pub(crate) fn keeps_open(&self) -> bool {
        self.keep_open
    }

    fn max_height(&self) -> f64 {
        *self.max_height.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[cfg(target_os = "macos")]
    fn set_max_height(&self, max: f64) {
        *self.max_height.lock().unwrap_or_else(|e| e.into_inner()) = max;
    }

    /// Wires up the listeners of the popover window, which exists once the application is ready.
    pub fn wire_window<R: Runtime>(self: &Arc<Self>, app: &AppHandle<R>) {
        match app.get_webview_window(POPOVER_LABEL) {
            Some(window) => self.wire(&window),
            None => tracing::warn!(
                "popover window not found during setup — event listeners were not registered"
            ),
        }
    }

    fn wire(self: &Arc<Self>, window: &impl PopoverWindow) {
        #[cfg(target_os = "macos")]
        macos::init_max_height(self, window);
        self.ensure_window_listeners(window);
    }

    /// Resizes the window to the size that the WebView asks for, with the height capped at `max_height`.
    fn resize(&self, window: &impl PopoverWindow, width: f64, height: f64) {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            tracing::trace!("[resize_popover] skipped: invalid dimensions ({width}, {height})");
            return;
        }
        let max = self.max_height();
        let capped = height.min(max);
        tracing::trace!("[resize_popover] requested={height}, max={max}, capped={capped}");
        if let Err(e) = window.set_size(LogicalSize::new(width, capped)) {
            tracing::error!("Failed to resize popover: {e}");
        }
    }

    /// Toggles popover visibility on tray click (show/hide).
    /// `tray_rect` is the position and size of the clicked tray icon.
    ///
    /// Debounces rapid successive calls (e.g., macOS double-click on tray icon)
    /// to prevent race conditions with window creation and visibility toggling.
    pub fn toggle<R: Runtime>(self: &Arc<Self>, app: &AppHandle<R>, tray_rect: Rect) {
        let now = Instant::now();
        {
            let mut last = self.last_toggle.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(prev) = *last {
                let elapsed = now.duration_since(prev);
                if elapsed < TOGGLE_DEBOUNCE {
                    tracing::trace!("[toggle] debounced ({}ms since last)", elapsed.as_millis());
                    return;
                }
            }
            *last = Some(now);
        }

        if let Err(e) = self.toggle_inner(app, tray_rect) {
            tracing::error!("Failed to toggle popover visibility: {e}");
        }
    }

    fn toggle_inner<R: Runtime>(
        self: &Arc<Self>,
        app: &AppHandle<R>,
        tray_rect: Rect,
    ) -> Result<(), PopoverError> {
        match app.get_webview_window(POPOVER_LABEL) {
            Some(window) => self.toggle_window(&window, tray_rect)?,
            None => {
                self.listener_registered.store(false, Ordering::Relaxed);
                self.open(&create_window(app)?, tray_rect)?;
            }
        }
        Ok(())
    }

    /// Hides the window when it is shown, and opens it at the tray otherwise.
    fn toggle_window(
        self: &Arc<Self>,
        window: &impl PopoverWindow,
        tray_rect: Rect,
    ) -> tauri::Result<()> {
        let visible = window
            .is_visible()
            .inspect_err(|e| {
                tracing::warn!("Failed to query popover visibility, assuming hidden: {e}");
            })
            .unwrap_or(false);
        if visible { window.hide() } else { self.open(window, tray_rect) }
    }

    fn open(self: &Arc<Self>, window: &impl PopoverWindow, tray_rect: Rect) -> tauri::Result<()> {
        self.ensure_window_listeners(window);
        self.show_at_tray(window, tray_rect)
    }

    /// Registers window event listeners, unless already registered.
    /// - Focused(true): recalculate max height (macOS only)
    /// - Focused(false): hide popover (unless `keep_open`)
    /// - Moved: recalculate max height (macOS only)
    fn ensure_window_listeners(self: &Arc<Self>, window: &impl PopoverWindow) {
        if self.listener_registered.swap(true, Ordering::AcqRel) {
            return;
        }
        let keep_open = self.keep_open;
        #[cfg(target_os = "macos")]
        let popover = Arc::clone(self);
        let w = window.clone();
        window.on_window_event(move |event| match event {
            WindowEvent::Focused(focused) => {
                match on_focus(*focused, keep_open, || w.is_visible().unwrap_or(false)) {
                    FocusAction::RefreshMaxHeight => {
                        #[cfg(target_os = "macos")]
                        macos::refresh_max_height_from_position(&popover, &w);
                    }
                    FocusAction::Hide => {
                        if let Err(e) = w.hide() {
                            tracing::error!("Failed to hide popover on focus loss: {e}");
                        }
                    }
                    FocusAction::Nothing => {}
                }
            }
            WindowEvent::Moved(position) => {
                #[cfg(target_os = "macos")]
                macos::refresh_max_height(&popover, &w, position);
                #[cfg(not(target_os = "macos"))]
                let _ = position;
            }
            _ => {}
        });
    }

    /// Positions the window near the tray icon rect, then shows it.
    /// On macOS, positions below the menu bar tray icon.
    /// On other platforms, it shows the window at its current position.
    fn show_at_tray(&self, window: &impl PopoverWindow, tray_rect: Rect) -> tauri::Result<()> {
        #[cfg(target_os = "macos")]
        {
            use tauri::LogicalPosition;

            let primary_scale = match window.primary_monitor()? {
                Some(m) => m.scale_factor,
                None => {
                    tracing::warn!(
                        "[show_at_tray] primary monitor not found, using scale=1.0 for tray position approximation"
                    );
                    1.0
                }
            };
            let tray_pos_approx = tray_rect.position.to_logical::<f64>(primary_scale);
            let monitor = window.monitor_from_point(tray_pos_approx)?;

            let scale = match &monitor {
                Some(m) => {
                    let s = m.scale_factor;
                    if (s - primary_scale).abs() > f64::EPSILON {
                        tracing::debug!(
                            "[show_at_tray] tray monitor scale={s} differs from primary scale={primary_scale}"
                        );
                    }
                    s
                }
                None => {
                    tracing::warn!(
                        "[show_at_tray] no monitor found at tray position ({}, {}), \
                         using primary scale={primary_scale}",
                        tray_pos_approx.x,
                        tray_pos_approx.y
                    );
                    primary_scale
                }
            };

            let tray_pos = tray_rect.position.to_logical::<f64>(scale);
            let tray_size = tray_rect.size.to_logical::<f64>(scale);
            let window_width = window.outer_size()?.to_logical::<f64>(scale).width;

            let (x, y) = macos::calculate_position(
                tray_pos.x,
                tray_pos.y,
                tray_size.width,
                tray_size.height,
                window_width,
                monitor.as_ref().map(MonitorGeometry::horizontal_bounds),
            );

            if let Some(m) = &monitor {
                let (_, monitor_bottom) = m.vertical_bounds();
                let max = macos::max_height_below(y, monitor_bottom);
                tracing::trace!(
                    "[show_at_tray] scale={}, y={y}, mon_bottom={monitor_bottom}, max={max}",
                    m.scale_factor
                );
                self.set_max_height(max);
            }

            tracing::trace!(
                "tray rect: pos=({}, {}), size=({}, {}), window pos=({x}, {y})",
                tray_pos.x,
                tray_pos.y,
                tray_size.width,
                tray_size.height,
            );

            window.set_position(LogicalPosition::new(x, y))?;
        }

        #[cfg(not(target_os = "macos"))]
        let _ = tray_rect;

        window.show()?;
        window.set_focus()
    }
}

/// What the popover's window does when its focus changes.
#[derive(Debug, PartialEq, Eq)]
enum FocusAction {
    /// It gained the focus: its limit of height follows where it is.
    RefreshMaxHeight,
    /// It lost the focus while shown: it closes, as a popover of the tray does.
    Hide,
    Nothing,
}

/// Decides what the window does when its focus changes. `keep_open` keeps it shown for inspecting it with the
/// development tools; `visible` is asked only when the window lost the focus.
fn on_focus(focused: bool, keep_open: bool, visible: impl FnOnce() -> bool) -> FocusAction {
    if focused {
        FocusAction::RefreshMaxHeight
    } else if !keep_open && visible() {
        FocusAction::Hide
    } else {
        FocusAction::Nothing
    }
}

/// Creates a popover window from the tauri.conf.json configuration.
/// Used as a fallback when the window does not exist (e.g., after destroy).
fn create_window<R: Runtime>(app: &AppHandle<R>) -> Result<WebviewWindow<R>, PopoverError> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == POPOVER_LABEL)
        .context(ConfigNotFoundError { label: POPOVER_LABEL.to_string() })?;
    Ok(WebviewWindowBuilder::from_config(app, config)?.build()?)
}

// What the popover does with its window is tested on a `FakeWindow`: the windows of Tauri's mock runtime report
// themselves shown, have no monitor and send no event. The tests on the mock runtime check the lookup of the window
// and the command.
#[cfg(test)]
mod tests {
    use super::fake_window::{FakeWindow, State as WindowState, WindowEvents};
    use super::*;
    use kodogu_desktop_injection::{OnDuplicate, Package};
    use kodogu_desktop_tauri_test::pending_app;
    use tauri::{Manager, PhysicalPosition, PhysicalSize};

    /// A tray icon's rectangle in physical pixels.
    fn tray(x: i32, y: i32, side: u32) -> Rect {
        Rect {
            position: PhysicalPosition::new(x, y).into(),
            size: PhysicalSize::new(side, side).into(),
        }
    }

    fn dummy_rect() -> Rect {
        tray(100, 10, 24)
    }

    /// What a test reads of the window: shown, focused, its size and the number of its listeners.
    fn seen(
        window: &FakeWindow,
        events: &WindowEvents,
    ) -> (bool, bool, Option<LogicalSize<f64>>, usize) {
        let listeners = events.listener_count();
        let state = window.state();
        (state.visible, state.focused, state.size, listeners)
    }

    macro_rules! a_click_on_the_tray {
        ($($name:ident: $window:expr => $seen:expr;)*) => {$(
            #[test]
            fn $name() {
                let (window, events) = FakeWindow::new($window);
                let popover = Arc::new(Popover::new(false));

                let result = popover.toggle_window(&window, dummy_rect());

                assert!(result.is_ok(), "{result:?}");
                assert_eq!(seen(&window, &events), $seen);
            }
        )*};
    }

    a_click_on_the_tray! {
        hides_the_window_when_it_is_shown:
            WindowState { visible: true, focused: true, ..Default::default() } => (false, false, None, 0);
        shows_and_focuses_the_window_with_its_listeners_when_it_is_hidden:
            WindowState::default() => (true, true, None, 1);
        // Shown, but taken as hidden: a window that is not hidden is better than none.
        shows_the_window_when_whether_it_is_shown_cannot_be_read:
            WindowState { visible: true, failing: vec!["is_visible"], ..Default::default() } => (true, true, None, 1);
    }

    #[test]
    fn registers_the_listeners_of_the_window_once_however_often_it_opens() {
        let (window, events) = FakeWindow::new(WindowState::default());
        let popover = Arc::new(Popover::new(false));

        for _ in 0..3 {
            popover.toggle_window(&window, dummy_rect()).unwrap();
            popover.toggle_window(&window, dummy_rect()).unwrap();
        }

        assert_eq!(seen(&window, &events), (false, false, None, 1));
    }

    #[test]
    fn neither_shows_nor_focuses_the_window_when_showing_it_fails() {
        let (window, events) =
            FakeWindow::new(WindowState { failing: vec!["show"], ..Default::default() });
        let popover = Arc::new(Popover::new(false));

        let result = popover.toggle_window(&window, dummy_rect());

        assert!(matches!(result, Err(tauri::Error::WindowNotFound)), "{result:?}");
        assert_eq!(seen(&window, &events), (false, false, None, 1));
    }

    macro_rules! an_event_of_the_window {
        ($($name:ident: keep_open $keep_open:expr, failing $failing:expr, $event:expr => shown $shown:expr;)*) => {$(
            #[test]
            fn $name() {
                let (window, events) = FakeWindow::new(WindowState {
                    visible: true,
                    focused: true,
                    failing: $failing,
                    ..Default::default()
                });
                let popover = Arc::new(Popover::new($keep_open));
                popover.wire(&window);

                events.send($event);

                assert_eq!(window.state().visible, $shown);
            }
        )*};
    }

    an_event_of_the_window! {
        the_window_hides_when_it_loses_the_focus:
            keep_open false, failing vec![], WindowEvent::Focused(false) => shown false;
        the_window_kept_open_stays_when_it_loses_the_focus:
            keep_open true, failing vec![], WindowEvent::Focused(false) => shown true;
        the_window_stays_when_hiding_it_on_the_loss_of_the_focus_fails:
            keep_open false, failing vec!["hide"], WindowEvent::Focused(false) => shown true;
        the_window_stays_when_it_gains_the_focus:
            keep_open false, failing vec![], WindowEvent::Focused(true) => shown true;
        the_window_stays_on_another_event:
            keep_open false, failing vec![], WindowEvent::Destroyed => shown true;
    }

    macro_rules! a_resize_from_the_webview {
        ($($name:ident: $width:expr, $height:expr, failing $failing:expr => $size:expr;)*) => {$(
            #[test]
            fn $name() {
                let (window, _events) = FakeWindow::new(WindowState { failing: $failing, ..Default::default() });

                Popover::new(false).resize(&window, $width, $height);

                assert_eq!(window.state().size, $size);
            }
        )*};
    }

    a_resize_from_the_webview! {
        sizes_the_window_as_asked_within_the_limit_of_height:
            320.0, 200.0, failing vec![] => Some(LogicalSize::new(320.0, 200.0));
        caps_the_height_at_the_limit:
            320.0, 900.0, failing vec![] => Some(LogicalSize::new(320.0, 600.0));
        ignores_a_width_that_is_not_a_number:
            f64::NAN, 200.0, failing vec![] => None;
        ignores_an_infinite_height:
            320.0, f64::INFINITY, failing vec![] => None;
        ignores_a_width_of_zero:
            0.0, 200.0, failing vec![] => None;
        ignores_a_negative_height:
            320.0, -1.0, failing vec![] => None;
        leaves_the_window_when_sizing_it_fails:
            320.0, 200.0, failing vec!["set_size"] => None;
    }

    /// An application without commands: these tests call the popover's methods, not its command.
    fn mock_app() -> tauri::App<tauri::test::MockRuntime> {
        pending_app(OnDuplicate::Reject).build().expect("build")
    }

    /// The command answers the IPC call with the popover that a test makes, without the foundation's build. The mock
    /// runtime ignores the size, and the command answers `null` with or without the window, so only the answer is
    /// observed.
    #[test]
    fn resize_popover_receives_a_popover_that_the_test_provides() {
        let app = pending_app(OnDuplicate::Reject)
            .add_package(
                Package::new(kodogu_desktop_injection::generate_commands![resize_popover])
                    .provide(Arc::new(Popover::new(false))),
            )
            .build()
            .unwrap();
        let webview = tauri::WebviewWindowBuilder::new(&app, POPOVER_LABEL, Default::default())
            .build()
            .unwrap();

        let response = kodogu_desktop_tauri_test::invoke(
            &webview,
            "resize_popover",
            serde_json::json!({"width": 320, "height": 200}),
        );

        assert_eq!(response, Ok(serde_json::Value::Null));
    }

    #[test]
    fn create_window_returns_config_not_found_when_no_popover_config() {
        let app = mock_app();
        let result = create_window(app.handle());
        assert!(matches!(result, Err(PopoverError::ConfigNotFound { .. })));
    }

    #[test]
    fn toggle_inner_attempts_create_when_no_window_exists() {
        let app = mock_app();
        assert!(app.get_webview_window(POPOVER_LABEL).is_none());
        let result = Arc::new(Popover::new(false)).toggle_inner(app.handle(), dummy_rect());
        assert!(matches!(result, Err(PopoverError::ConfigNotFound { .. })));
    }

    /// The mock runtime's window reports itself shown, so the click hides it.
    #[test]
    fn toggle_inner_toggles_the_window_that_exists() {
        let app = mock_app();
        tauri::WebviewWindowBuilder::new(&app, POPOVER_LABEL, Default::default())
            .build()
            .unwrap();
        let popover = Arc::new(Popover::new(false));

        let result = popover.toggle_inner(app.handle(), dummy_rect());

        assert!(result.is_ok(), "{result:?}");
        assert!(!popover.listener_registered.load(Ordering::Acquire));
    }

    #[test]
    fn wires_the_listeners_of_the_window_that_exists() {
        let app = mock_app();
        tauri::WebviewWindowBuilder::new(&app, POPOVER_LABEL, Default::default())
            .build()
            .unwrap();
        let popover = Arc::new(Popover::new(false));

        popover.wire_window(app.handle());

        assert!(popover.listener_registered.load(Ordering::Acquire));
    }

    #[test]
    fn wires_nothing_without_the_window() {
        let app = mock_app();
        let popover = Arc::new(Popover::new(false));

        popover.wire_window(app.handle());

        assert!(!popover.listener_registered.load(Ordering::Acquire));
    }

    #[test]
    fn the_window_refreshes_its_limit_of_height_when_it_gains_the_focus() {
        assert_eq!(on_focus(true, false, || true), FocusAction::RefreshMaxHeight);
    }

    #[test]
    fn the_window_hides_when_it_loses_the_focus_while_shown() {
        assert_eq!(on_focus(false, false, || true), FocusAction::Hide);
    }

    #[test]
    fn the_window_stays_when_it_loses_the_focus_and_is_kept_open() {
        assert_eq!(on_focus(false, true, || true), FocusAction::Nothing);
    }

    #[test]
    fn the_window_does_nothing_when_it_loses_the_focus_while_hidden() {
        assert_eq!(on_focus(false, false, || false), FocusAction::Nothing);
    }

    #[test]
    fn toggle_debounces_rapid_calls() {
        let app = mock_app();
        let popover = Arc::new(Popover::new(false));
        let last_toggle = || *popover.last_toggle.lock().unwrap();

        popover.toggle(app.handle(), dummy_rect());
        let accepted = last_toggle();
        popover.toggle(app.handle(), dummy_rect());

        assert!(accepted.is_some());
        assert_eq!(last_toggle(), accepted);
    }

    /// The placement below the tray and the limit of height, from the monitors.
    #[cfg(target_os = "macos")]
    mod on_macos {
        use super::*;
        use tauri::LogicalPosition;

        /// 1440 × 900 logical pixels at the scale factor 2.
        const RETINA: MonitorGeometry = MonitorGeometry {
            scale_factor: 2.0,
            position: PhysicalPosition { x: 0, y: 0 },
            size: PhysicalSize { width: 2880, height: 1800 },
        };
        /// 1440 × 900 logical pixels at the scale factor 1.
        const PLAIN: MonitorGeometry = MonitorGeometry {
            scale_factor: 1.0,
            position: PhysicalPosition { x: 0, y: 0 },
            size: PhysicalSize { width: 1440, height: 900 },
        };
        /// 1920 × 1080 at the scale factor 1, right of `RETINA`.
        const SIDE: MonitorGeometry = MonitorGeometry {
            scale_factor: 1.0,
            position: PhysicalPosition { x: 1440, y: 0 },
            size: PhysicalSize { width: 1920, height: 1080 },
        };

        /// A limit of height that an earlier placement left, which a failed or empty lookup keeps.
        const KEPT: f64 = 700.0;

        fn screens(
            primary: Option<MonitorGeometry>,
            monitors: &[MonitorGeometry],
            width: u32,
        ) -> WindowState {
            WindowState {
                primary_monitor: primary,
                monitors: monitors.to_vec(),
                outer_size: PhysicalSize::new(width, 480),
                ..Default::default()
            }
        }

        macro_rules! a_placement_at_the_tray {
            ($($name:ident: $window:expr, $tray:expr => at ($x:expr, $y:expr), max_height $max:expr;)*) => {$(
                #[test]
                fn $name() {
                    let (window, _events) = FakeWindow::new($window);
                    let popover = Popover::new(false);
                    popover.set_max_height(KEPT);

                    let result = popover.show_at_tray(&window, $tray);

                    assert!(result.is_ok(), "{result:?}");
                    let state = window.state();
                    assert_eq!(
                        (state.position, state.visible, state.focused, popover.max_height()),
                        (Some(LogicalPosition::new($x, $y)), true, true, $max)
                    );
                }
            )*};
        }

        a_placement_at_the_tray! {
            // 1000 + 12 - 160, 0 + 24 + 4; 900 - 28 - 8
            centers_the_window_below_the_tray_and_limits_its_height_to_the_monitor:
                screens(Some(RETINA), &[RETINA], 640), tray(2000, 0, 48) => at (852.0, 28.0), max_height 864.0;
            takes_the_scale_factor_1_without_a_primary_monitor:
                screens(None, &[PLAIN], 320), tray(1000, 0, 24) => at (852.0, 28.0), max_height 864.0;
            // The tray at 1500 by the primary scale is on `SIDE`: 3000 + 12 - 320, within 1440 to 3360 - 640;
            // 1080 - 28 - 8
            takes_the_scale_factor_of_the_monitor_of_the_tray:
                screens(Some(RETINA), &[RETINA, SIDE], 640), tray(3000, 0, 24) => at (2692.0, 28.0), max_height 1044.0;
            // 4000 + 12 - 160, unclamped; the limit of height stays
            keeps_the_limit_of_height_when_the_tray_is_on_no_monitor:
                screens(Some(RETINA), &[RETINA], 640), tray(8000, 0, 48) => at (3852.0, 28.0), max_height KEPT;
        }

        macro_rules! a_placement_that_fails {
            ($($name:ident: failing $method:expr;)*) => {$(
                #[test]
                fn $name() {
                    let (window, events) = FakeWindow::new(WindowState {
                        failing: vec![$method],
                        ..screens(Some(RETINA), &[RETINA], 640)
                    });

                    let result = Popover::new(false).show_at_tray(&window, tray(2000, 0, 48));

                    assert!(matches!(result, Err(tauri::Error::WindowNotFound)), "{result:?}");
                    assert_eq!(seen(&window, &events), (false, false, None, 0));
                }
            )*};
        }

        a_placement_that_fails! {
            does_not_show_the_window_without_the_primary_monitor_read: failing "primary_monitor";
            does_not_show_the_window_without_the_monitor_of_the_tray_read: failing "monitor_from_point";
            does_not_show_the_window_without_its_size_read: failing "outer_size";
            does_not_show_the_window_that_cannot_be_placed: failing "set_position";
        }

        macro_rules! the_first_limit_of_height {
            ($($name:ident: $window:expr => $max:expr;)*) => {$(
                #[test]
                fn $name() {
                    let (window, _events) = FakeWindow::new($window);
                    let popover = Arc::new(Popover::new(false));
                    popover.set_max_height(KEPT);

                    popover.wire(&window);

                    assert_eq!(popover.max_height(), $max);
                }
            )*};
        }

        the_first_limit_of_height! {
            // 900 - 0 - 8
            reaches_from_the_top_of_the_primary_monitor: screens(Some(RETINA), &[], 640) => 892.0;
            stays_without_a_primary_monitor: screens(None, &[], 640) => KEPT;
            stays_when_the_primary_monitor_cannot_be_read:
                WindowState { failing: vec!["primary_monitor"], ..screens(Some(RETINA), &[], 640) }
                    => KEPT;
        }

        macro_rules! a_limit_of_height_after_an_event {
            ($($name:ident: failing $failing:expr, $event:expr => $max:expr;)*) => {$(
                #[test]
                fn $name() {
                    // At the window's scale 2, the point (2000, 56) is (1000, 28) on `RETINA`; at the scale 1 it
                    // would be on `SIDE`.
                    let (window, events) = FakeWindow::new(WindowState {
                        failing: $failing,
                        scale_factor: 2.0,
                        outer_position: PhysicalPosition::new(2000, 56),
                        ..screens(None, &[RETINA, SIDE], 640)
                    });
                    let popover = Arc::new(Popover::new(false));
                    popover.set_max_height(KEPT);
                    popover.wire(&window);

                    events.send($event);

                    assert_eq!(popover.max_height(), $max);
                }
            )*};
        }

        a_limit_of_height_after_an_event! {
            // 900 - 28 - 8 on `RETINA`
            follows_the_window_when_it_gains_the_focus:
                failing vec![], WindowEvent::Focused(true) => 864.0;
            stays_when_the_position_of_the_window_cannot_be_read:
                failing vec!["outer_position"], WindowEvent::Focused(true) => KEPT;
            follows_the_window_when_it_moves:
                failing vec![], WindowEvent::Moved(PhysicalPosition::new(2000, 56)) => 864.0;
            // 1080 - 56 - 8 on `SIDE`, where the scale 1 puts the point
            finds_the_monitor_by_the_scale_factor_1_when_the_windows_own_cannot_be_read:
                failing vec!["scale_factor"], WindowEvent::Moved(PhysicalPosition::new(2000, 56)) => 1016.0;
            stays_when_the_window_moves_onto_no_monitor:
                failing vec![], WindowEvent::Moved(PhysicalPosition::new(10000, 56)) => KEPT;
            stays_when_the_monitor_of_the_window_cannot_be_read:
                failing vec!["monitor_from_point"], WindowEvent::Moved(PhysicalPosition::new(2000, 56)) => KEPT;
        }
    }
}
