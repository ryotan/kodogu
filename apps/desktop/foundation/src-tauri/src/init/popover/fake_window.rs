//! A window of the popover for the tests: it keeps what is done with it and answers from the monitors that a test
//! gives it. The listeners registered on it belong to its `WindowEvents`, as Tauri's belong to the runtime, not to a
//! handle of the window: a listener holds a clone of the window, which would otherwise keep itself alive.

use std::sync::{Arc, Mutex, MutexGuard, Weak};

#[cfg(target_os = "macos")]
use tauri::{LogicalPosition, PhysicalPosition, PhysicalSize};
use tauri::{LogicalSize, WindowEvent};

#[cfg(target_os = "macos")]
use super::window::MonitorGeometry;
use super::window::PopoverWindow;

type Listener = Box<dyn Fn(&WindowEvent) + Send>;

/// The state of a `FakeWindow`. A test sets what the window answers, and reads what was done with it.
pub(super) struct State {
    pub(super) visible: bool,
    pub(super) focused: bool,
    pub(super) size: Option<LogicalSize<f64>>,
    /// The methods that fail, by name.
    pub(super) failing: Vec<&'static str>,
    #[cfg(target_os = "macos")]
    pub(super) position: Option<LogicalPosition<f64>>,
    #[cfg(target_os = "macos")]
    pub(super) scale_factor: f64,
    #[cfg(target_os = "macos")]
    pub(super) outer_size: PhysicalSize<u32>,
    #[cfg(target_os = "macos")]
    pub(super) outer_position: PhysicalPosition<i32>,
    #[cfg(target_os = "macos")]
    pub(super) primary_monitor: Option<MonitorGeometry>,
    #[cfg(target_os = "macos")]
    pub(super) monitors: Vec<MonitorGeometry>,
}

impl Default for State {
    /// A hidden window of the configuration's size, on no monitor.
    fn default() -> Self {
        Self {
            visible: false,
            focused: false,
            size: None,
            failing: Vec::new(),
            #[cfg(target_os = "macos")]
            position: None,
            #[cfg(target_os = "macos")]
            scale_factor: 1.0,
            #[cfg(target_os = "macos")]
            outer_size: PhysicalSize::new(480, 480),
            #[cfg(target_os = "macos")]
            outer_position: PhysicalPosition::new(0, 0),
            #[cfg(target_os = "macos")]
            primary_monitor: None,
            #[cfg(target_os = "macos")]
            monitors: Vec::new(),
        }
    }
}

#[derive(Clone)]
pub(super) struct FakeWindow {
    state: Arc<Mutex<State>>,
    listeners: Weak<Mutex<Vec<Listener>>>,
}

/// The source of a `FakeWindow`'s events, which owns the listeners registered on the window. Dropping it drops them,
/// and what they hold.
pub(super) struct WindowEvents {
    listeners: Arc<Mutex<Vec<Listener>>>,
}

impl WindowEvents {
    pub(super) fn listener_count(&self) -> usize {
        self.listeners.lock().unwrap().len()
    }

    /// Sends an event to the listeners, as the window system does. The listeners call the window, whose state has a
    /// lock of its own.
    pub(super) fn send(&self, event: WindowEvent) {
        for listener in self.listeners.lock().unwrap().iter() {
            listener(&event);
        }
    }
}

impl FakeWindow {
    pub(super) fn new(state: State) -> (Self, WindowEvents) {
        let listeners = Arc::default();
        let window =
            Self { state: Arc::new(Mutex::new(state)), listeners: Arc::downgrade(&listeners) };
        (window, WindowEvents { listeners })
    }

    pub(super) fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    fn answer(&self, method: &'static str) -> tauri::Result<()> {
        if self.state().failing.contains(&method) {
            Err(tauri::Error::WindowNotFound)
        } else {
            Ok(())
        }
    }
}

impl PopoverWindow for FakeWindow {
    fn is_visible(&self) -> tauri::Result<bool> {
        self.answer("is_visible")?;
        Ok(self.state().visible)
    }

    fn hide(&self) -> tauri::Result<()> {
        self.answer("hide")?;
        let mut state = self.state();
        state.visible = false;
        state.focused = false;
        Ok(())
    }

    fn show(&self) -> tauri::Result<()> {
        self.answer("show")?;
        self.state().visible = true;
        Ok(())
    }

    fn set_focus(&self) -> tauri::Result<()> {
        self.answer("set_focus")?;
        self.state().focused = true;
        Ok(())
    }

    fn set_size(&self, size: LogicalSize<f64>) -> tauri::Result<()> {
        self.answer("set_size")?;
        self.state().size = Some(size);
        Ok(())
    }

    fn on_window_event<F: Fn(&WindowEvent) + Send + 'static>(&self, listener: F) {
        // Without its events, the window is gone, and so is the listener.
        if let Some(listeners) = self.listeners.upgrade() {
            listeners.lock().unwrap().push(Box::new(listener));
        }
    }

    #[cfg(target_os = "macos")]
    fn set_position(&self, position: LogicalPosition<f64>) -> tauri::Result<()> {
        self.answer("set_position")?;
        self.state().position = Some(position);
        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn outer_size(&self) -> tauri::Result<PhysicalSize<u32>> {
        self.answer("outer_size")?;
        Ok(self.state().outer_size)
    }

    #[cfg(target_os = "macos")]
    fn outer_position(&self) -> tauri::Result<PhysicalPosition<i32>> {
        self.answer("outer_position")?;
        Ok(self.state().outer_position)
    }

    #[cfg(target_os = "macos")]
    fn scale_factor(&self) -> tauri::Result<f64> {
        self.answer("scale_factor")?;
        Ok(self.state().scale_factor)
    }

    #[cfg(target_os = "macos")]
    fn primary_monitor(&self) -> tauri::Result<Option<MonitorGeometry>> {
        self.answer("primary_monitor")?;
        Ok(self.state().primary_monitor)
    }

    #[cfg(target_os = "macos")]
    fn monitor_from_point(
        &self,
        point: LogicalPosition<f64>,
    ) -> tauri::Result<Option<MonitorGeometry>> {
        self.answer("monitor_from_point")?;
        Ok(self.state().monitors.iter().copied().find(|monitor| {
            let (left, right) = monitor.horizontal_bounds();
            let (top, bottom) = monitor.vertical_bounds();
            (left..right).contains(&point.x) && (top..bottom).contains(&point.y)
        }))
    }
}
