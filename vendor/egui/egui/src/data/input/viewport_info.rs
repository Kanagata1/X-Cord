use crate::emath::{Rect, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum ViewportEvent {
    Close,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct ViewportInfo {
    pub parent: Option<crate::ViewportId>,

    pub title: Option<String>,

    pub events: Vec<ViewportEvent>,

    pub native_pixels_per_point: Option<f32>,

    pub monitor_size: Option<Vec2>,

    pub monitor_refresh_rate: Option<f32>,

    pub inner_rect: Option<Rect>,

    pub outer_rect: Option<Rect>,

    pub minimized: Option<bool>,

    pub maximized: Option<bool>,

    pub fullscreen: Option<bool>,

    pub focused: Option<bool>,

    pub occluded: Option<bool>,
}

impl ViewportInfo {
    pub fn visible(&self) -> Option<bool> {
        match (self.minimized, self.occluded) {
            (Some(true), _) | (_, Some(true)) => Some(false),
            (Some(false), Some(false)) => Some(true),
            (_, None) | (None, _) => None,
        }
    }

    pub fn close_requested(&self) -> bool {
        self.events.contains(&ViewportEvent::Close)
    }

    pub fn take(&mut self) -> Self {
        Self {
            parent: self.parent,
            title: self.title.clone(),
            events: core::mem::take(&mut self.events),
            native_pixels_per_point: self.native_pixels_per_point,
            monitor_size: self.monitor_size,
            monitor_refresh_rate: self.monitor_refresh_rate,
            inner_rect: self.inner_rect,
            outer_rect: self.outer_rect,
            minimized: self.minimized,
            maximized: self.maximized,
            fullscreen: self.fullscreen,
            focused: self.focused,
            occluded: self.occluded,
        }
    }

    pub fn ui(&self, ui: &mut crate::Ui) {
        let Self {
            parent,
            title,
            events,
            native_pixels_per_point,
            monitor_size,
            monitor_refresh_rate,
            inner_rect,
            outer_rect,
            minimized,
            maximized,
            fullscreen,
            focused,
            occluded,
        } = self;

        crate::Grid::new("viewport_info").show(ui, |ui| {
            ui.label("Parent:");
            ui.label(opt_as_str(parent));
            ui.end_row();

            ui.label("Title:");
            ui.label(opt_as_str(title));
            ui.end_row();

            ui.label("Events:");
            ui.label(format!("{events:?}"));
            ui.end_row();

            ui.label("Native pixels-per-point:");
            ui.label(opt_as_str(native_pixels_per_point));
            ui.end_row();

            ui.label("Monitor size:");
            ui.label(opt_as_str(monitor_size));
            ui.end_row();

            ui.label("Monitor refresh rate (Hz):");
            ui.label(opt_as_str(monitor_refresh_rate));
            ui.end_row();

            ui.label("Inner rect:");
            ui.label(opt_rect_as_string(inner_rect));
            ui.end_row();

            ui.label("Outer rect:");
            ui.label(opt_rect_as_string(outer_rect));
            ui.end_row();

            ui.label("Minimized:");
            ui.label(opt_as_str(minimized));
            ui.end_row();

            ui.label("Maximized:");
            ui.label(opt_as_str(maximized));
            ui.end_row();

            ui.label("Fullscreen:");
            ui.label(opt_as_str(fullscreen));
            ui.end_row();

            ui.label("Focused:");
            ui.label(opt_as_str(focused));
            ui.end_row();

            ui.label("Occluded:");
            ui.label(opt_as_str(occluded));
            ui.end_row();

            let visible = self.visible();

            ui.label("Visible:");
            ui.label(opt_as_str(&visible));
            ui.end_row();

            #[expect(clippy::ref_option)]
            fn opt_rect_as_string(v: &Option<Rect>) -> String {
                v.as_ref().map_or(String::new(), |r| {
                    format!("Pos: {:?}, size: {:?}", r.min, r.size())
                })
            }

            #[expect(clippy::ref_option)]
            fn opt_as_str<T: core::fmt::Debug>(v: &Option<T>) -> String {
                v.as_ref().map_or(String::new(), |v| format!("{v:?}"))
            }
        });
    }
}
