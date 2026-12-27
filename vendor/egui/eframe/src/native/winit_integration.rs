use std::{sync::Arc, time::Instant};

use winit::{
    event_loop::ActiveEventLoop,
    window::{Window, WindowId},
};

use egui::ViewportId;
#[cfg(feature = "accesskit")]
use egui_winit::accesskit_winit;

pub fn is_invisible_or_minimized(window: &Window) -> bool {
    window.is_visible() == Some(false) || window.is_minimized() == Some(true)
}

pub(crate) fn repaint_for_event(
    app: &mut dyn crate::App,
    event: &winit::event::WindowEvent,
    default: bool,
) -> bool {
    app.repaint_on_window_event(event).unwrap_or(default)
}

pub(crate) fn repaint_for_device_event(
    app: &mut dyn crate::App,
    event: &winit::event::DeviceEvent,
    default: bool,
) -> bool {
    app.repaint_on_device_event(event).unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::{repaint_for_device_event, repaint_for_event};

    struct TestApp {
        answer: Option<bool>,
    }

    impl crate::App for TestApp {
        fn ui(&mut self, _ui: &mut egui::Ui, _frame: &mut crate::Frame) {}

        fn repaint_on_window_event(&mut self, _event: &winit::event::WindowEvent) -> Option<bool> {
            self.answer
        }

        fn repaint_on_device_event(&mut self, _event: &winit::event::DeviceEvent) -> Option<bool> {
            self.answer
        }
    }

    #[test]
    fn the_app_can_override_the_repaint_an_event_asks_for() {
        let window_event = winit::event::WindowEvent::Focused(true);
        let device_event = winit::event::DeviceEvent::MouseMotion { delta: (1.0, 2.0) };
        for (answer, default, expected) in [
            (None, true, true),
            (None, false, false),
            (Some(false), true, false),
            (Some(true), false, true),
        ] {
            let mut app = TestApp { answer };
            assert_eq!(
                repaint_for_event(&mut app, &window_event, default),
                expected,
                "{answer:?} over {default} for a window event"
            );
            assert_eq!(
                repaint_for_device_event(&mut app, &device_event, default),
                expected,
                "{answer:?} over {default} for a device event"
            );
        }
    }
}

pub fn sleep_if_invisible_or_minimized(window: Option<&Window>) {
    if window.is_some_and(is_invisible_or_minimized) {
        profiling::scope!("minimized_sleep");
        std::thread::sleep(core::time::Duration::from_millis(10));
    }
}

pub fn shows_views_below(platform_output: &egui::PlatformOutput) -> bool {
    platform_output
        .embedded_views
        .iter()
        .any(|view| view.side == egui::EmbeddedViewPlacement::Below)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassMode {
    Full,

    LogicOnly,

    PaintOnly,
}

pub fn create_egui_context(storage: Option<&dyn crate::Storage>) -> egui::Context {
    profiling::function_scope!();

    pub const IS_DESKTOP: bool = cfg!(any(
        target_os = "freebsd",
        target_os = "linux",
        target_os = "macos",
        target_os = "openbsd",
        target_os = "windows",
    ));

    let egui_ctx = egui::Context::default();

    egui_ctx.set_embed_viewports(!IS_DESKTOP);

    egui_ctx.options_mut(|o| {
        // eframe supports multi-pass (Context::request_discard).
        #[expect(clippy::unwrap_used)]
        {
            o.max_passes = 2.try_into().unwrap();
        }
    });

    let memory = crate::native::epi_integration::load_egui_memory(storage).unwrap_or_default();
    egui_ctx.memory_mut(|mem| *mem = memory);

    egui_ctx
}

#[derive(Debug)]
pub enum UserEvent {
    RequestRepaint {
        viewport_id: ViewportId,

        when: Instant,

        cumulative_pass_nr: u64,
    },

    PaintOnly {
        viewport_id: ViewportId,

        when: Instant,
    },

    #[cfg(feature = "accesskit")]
    AccessKitActionRequest(accesskit_winit::Event),
}

#[cfg(feature = "accesskit")]
impl From<accesskit_winit::Event> for UserEvent {
    fn from(inner: accesskit_winit::Event) -> Self {
        Self::AccessKitActionRequest(inner)
    }
}

pub trait WinitApp {
    fn egui_ctx(&self) -> Option<&egui::Context>;

    fn window(&self, window_id: WindowId) -> Option<Arc<Window>>;

    fn window_id_from_viewport_id(&self, id: ViewportId) -> Option<WindowId>;

    fn save(&mut self);

    fn save_and_destroy(&mut self);

    fn run_ui_and_paint(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        mode: PassMode,
    ) -> crate::Result<EventResult>;

    fn suspended(&mut self, event_loop: &ActiveEventLoop) -> crate::Result<EventResult>;

    fn resumed(&mut self, event_loop: &ActiveEventLoop) -> crate::Result<EventResult>;

    fn device_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) -> crate::Result<EventResult>;

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: winit::event::WindowEvent,
    ) -> crate::Result<EventResult>;

    #[cfg(feature = "accesskit")]
    fn on_accesskit_event(&mut self, event: accesskit_winit::Event) -> crate::Result<EventResult>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventResult {
    Wait,

    RepaintNow(WindowId),

    RepaintNext(WindowId),

    RepaintAt(WindowId, Instant),

    Save,

    CloseRequested,

    Exit,
}

#[cfg(feature = "accesskit")]
pub(crate) fn on_accesskit_window_event(
    egui_winit: &mut egui_winit::State,
    window_id: WindowId,
    event: &accesskit_winit::WindowEvent,
) -> EventResult {
    match event {
        accesskit_winit::WindowEvent::InitialTreeRequested => {
            egui_winit.egui_ctx().enable_accesskit();
            // Because we can't provide the initial tree synchronously
            // (because that would require the activation handler to access
            // the same mutable state as the winit event handler), some
            // AccessKit platform adapters will use a placeholder tree
            // until we send the first tree update. To minimize the possible
            // bad effects of that workaround, repaint and send the tree
            // immediately.
            EventResult::RepaintNow(window_id)
        }
        accesskit_winit::WindowEvent::ActionRequested(request) => {
            egui_winit.on_accesskit_action_request(request.clone());
            // As a form of user input, accessibility actions should cause
            // a repaint, but not until the next regular frame.
            EventResult::RepaintNext(window_id)
        }
        accesskit_winit::WindowEvent::AccessibilityDeactivated => {
            egui_winit.egui_ctx().disable_accesskit();
            // Disabling AccessKit support should have no visible effect,
            // so there's no need to repaint.
            EventResult::Wait
        }
    }
}
