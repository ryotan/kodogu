#[cfg(target_os = "macos")]
use tauri::{LogicalPosition, Monitor, PhysicalPosition, PhysicalSize};
use tauri::{LogicalSize, Runtime, WebviewWindow, WindowEvent};

/// What the popover does with its window and asks of it. The application's window is a `WebviewWindow`; the tests give
/// one that keeps what is done with it, since the windows of Tauri's mock runtime report themselves shown, have no
/// monitor and send no event.
pub(super) trait PopoverWindow: Clone + Send + 'static {
    fn is_visible(&self) -> tauri::Result<bool>;
    fn hide(&self) -> tauri::Result<()>;
    fn show(&self) -> tauri::Result<()>;
    fn set_focus(&self) -> tauri::Result<()>;
    fn set_size(&self, size: LogicalSize<f64>) -> tauri::Result<()>;
    fn on_window_event<F: Fn(&WindowEvent) + Send + 'static>(&self, listener: F);
    #[cfg(target_os = "macos")]
    fn set_position(&self, position: LogicalPosition<f64>) -> tauri::Result<()>;
    #[cfg(target_os = "macos")]
    fn outer_size(&self) -> tauri::Result<PhysicalSize<u32>>;
    #[cfg(target_os = "macos")]
    fn outer_position(&self) -> tauri::Result<PhysicalPosition<i32>>;
    #[cfg(target_os = "macos")]
    fn scale_factor(&self) -> tauri::Result<f64>;
    #[cfg(target_os = "macos")]
    fn primary_monitor(&self) -> tauri::Result<Option<MonitorGeometry>>;
    #[cfg(target_os = "macos")]
    fn monitor_from_point(
        &self,
        point: LogicalPosition<f64>,
    ) -> tauri::Result<Option<MonitorGeometry>>;
}

/// A monitor's scale factor, position and size, which place the popover.
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MonitorGeometry {
    pub(super) scale_factor: f64,
    pub(super) position: PhysicalPosition<i32>,
    pub(super) size: PhysicalSize<u32>,
}

#[cfg(target_os = "macos")]
impl MonitorGeometry {
    /// The monitor's left and right edges in logical pixels at its own scale factor.
    pub(super) fn horizontal_bounds(&self) -> (f64, f64) {
        let position = self.position.to_logical::<f64>(self.scale_factor);
        let size = self.size.to_logical::<f64>(self.scale_factor);
        (position.x, position.x + size.width)
    }

    /// The monitor's top and bottom edges in logical pixels at its own scale factor.
    pub(super) fn vertical_bounds(&self) -> (f64, f64) {
        let position = self.position.to_logical::<f64>(self.scale_factor);
        let size = self.size.to_logical::<f64>(self.scale_factor);
        (position.y, position.y + size.height)
    }
}

#[cfg(target_os = "macos")]
impl From<&Monitor> for MonitorGeometry {
    fn from(monitor: &Monitor) -> Self {
        Self {
            scale_factor: monitor.scale_factor(),
            position: *monitor.position(),
            size: *monitor.size(),
        }
    }
}

impl<R: Runtime> PopoverWindow for WebviewWindow<R> {
    fn is_visible(&self) -> tauri::Result<bool> {
        WebviewWindow::is_visible(self)
    }

    fn hide(&self) -> tauri::Result<()> {
        WebviewWindow::hide(self)
    }

    fn show(&self) -> tauri::Result<()> {
        WebviewWindow::show(self)
    }

    fn set_focus(&self) -> tauri::Result<()> {
        WebviewWindow::set_focus(self)
    }

    fn set_size(&self, size: LogicalSize<f64>) -> tauri::Result<()> {
        WebviewWindow::set_size(self, size)
    }

    fn on_window_event<F: Fn(&WindowEvent) + Send + 'static>(&self, listener: F) {
        WebviewWindow::on_window_event(self, listener);
    }

    #[cfg(target_os = "macos")]
    fn set_position(&self, position: LogicalPosition<f64>) -> tauri::Result<()> {
        WebviewWindow::set_position(self, position)
    }

    #[cfg(target_os = "macos")]
    fn outer_size(&self) -> tauri::Result<PhysicalSize<u32>> {
        WebviewWindow::outer_size(self)
    }

    #[cfg(target_os = "macos")]
    fn outer_position(&self) -> tauri::Result<PhysicalPosition<i32>> {
        WebviewWindow::outer_position(self)
    }

    #[cfg(target_os = "macos")]
    fn scale_factor(&self) -> tauri::Result<f64> {
        WebviewWindow::scale_factor(self)
    }

    #[cfg(target_os = "macos")]
    fn primary_monitor(&self) -> tauri::Result<Option<MonitorGeometry>> {
        Ok(WebviewWindow::primary_monitor(self)?.as_ref().map(MonitorGeometry::from))
    }

    #[cfg(target_os = "macos")]
    fn monitor_from_point(
        &self,
        point: LogicalPosition<f64>,
    ) -> tauri::Result<Option<MonitorGeometry>> {
        Ok(WebviewWindow::monitor_from_point(self, point.x, point.y)?
            .as_ref()
            .map(MonitorGeometry::from))
    }
}
