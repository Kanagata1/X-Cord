use crate::{OrderedViewportIdMap, Theme, ViewportId, ViewportIdMap, emath::Rect};

use super::{DroppedFileHandle, Event, HoveredFile, SafeAreaInsets, ViewportInfo};

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct RawInput {
    pub viewport_id: ViewportId,

    pub viewports: ViewportIdMap<ViewportInfo>,

    pub safe_area_insets: Option<SafeAreaInsets>,

    pub screen_rect: Option<Rect>,

    pub max_texture_side: Option<usize>,

    pub time: Option<f64>,

    pub predicted_dt: f32,

    pub events: Vec<Event>,

    pub repaint_on_pointer_move: bool,

    pub hovered_files: Vec<HoveredFile>,

    #[cfg_attr(
        not(target_arch = "wasm32"),
        doc = "Call [`crate::DroppedFile::bytes`] to read a dropped file."
    )]
    #[cfg_attr(
        target_arch = "wasm32",
        doc = "Call [`crate::DroppedFile::bytes_async`] to read a dropped file."
    )]
    #[cfg_attr(feature = "serde", serde(skip))]
    pub dropped_files: Vec<DroppedFileHandle>,

    pub focused: bool,

    pub system_theme: Option<Theme>,
}

impl Default for RawInput {
    fn default() -> Self {
        Self {
            viewport_id: ViewportId::ROOT,
            viewports: core::iter::once((ViewportId::ROOT, Default::default())).collect(),
            screen_rect: None,
            max_texture_side: None,
            time: None,
            predicted_dt: 1.0 / 60.0,
            events: vec![],
            repaint_on_pointer_move: true,
            hovered_files: Default::default(),
            dropped_files: Default::default(),
            focused: true, // integrations opt into global focus tracking
            system_theme: None,
            safe_area_insets: Default::default(),
        }
    }
}

impl RawInput {
    #[inline]
    pub fn viewport(&self) -> &ViewportInfo {
        self.viewports.get(&self.viewport_id).expect("Failed to find current viewport in egui RawInput. This is the fault of the egui backend")
    }

    pub fn take(&mut self) -> Self {
        Self {
            viewport_id: self.viewport_id,
            viewports: self
                .viewports
                .iter_mut()
                .map(|(id, info)| (*id, info.take()))
                .collect(),
            screen_rect: self.screen_rect.take(),
            safe_area_insets: self.safe_area_insets.take(),
            max_texture_side: self.max_texture_side.take(),
            time: self.time,
            predicted_dt: self.predicted_dt,
            events: core::mem::take(&mut self.events),
            repaint_on_pointer_move: self.repaint_on_pointer_move,
            hovered_files: self.hovered_files.clone(),
            dropped_files: core::mem::take(&mut self.dropped_files),
            focused: self.focused,
            system_theme: self.system_theme,
        }
    }

    pub fn append(&mut self, newer: Self) {
        let Self {
            viewport_id: viewport_ids,
            viewports,
            screen_rect,
            max_texture_side,
            time,
            predicted_dt,
            mut events,
            repaint_on_pointer_move,
            mut hovered_files,
            mut dropped_files,
            focused,
            system_theme,
            safe_area_insets: safe_area,
        } = newer;

        self.viewport_id = viewport_ids;
        self.viewports = viewports;
        self.screen_rect = screen_rect.or(self.screen_rect);
        self.max_texture_side = max_texture_side.or(self.max_texture_side);
        self.time = time; // use latest time
        self.predicted_dt = predicted_dt; // use latest dt
        self.events.append(&mut events);
        self.repaint_on_pointer_move = repaint_on_pointer_move;
        self.hovered_files.append(&mut hovered_files);
        self.dropped_files.append(&mut dropped_files);
        self.focused = focused;
        self.system_theme = system_theme;
        self.safe_area_insets = safe_area.or(self.safe_area_insets);
    }
}

impl RawInput {
    pub fn ui(&self, ui: &mut crate::Ui) {
        let Self {
            viewport_id,
            viewports,
            screen_rect,
            max_texture_side,
            time,
            predicted_dt,
            events,
            repaint_on_pointer_move,
            hovered_files,
            dropped_files,
            focused,
            system_theme,
            safe_area_insets: safe_area,
        } = self;

        ui.label(format!("Active viewport: {viewport_id:?}"));
        ui.label(format!(
            "repaint_on_pointer_move: {repaint_on_pointer_move}"
        ));
        let ordered_viewports = viewports
            .iter()
            .map(|(id, value)| (*id, value))
            .collect::<OrderedViewportIdMap<_>>();
        for (id, viewport) in ordered_viewports {
            ui.group(|ui| {
                ui.label(format!("Viewport {id:?}"));
                ui.push_id(id, |ui| {
                    viewport.ui(ui);
                });
            });
        }
        ui.label(format!("screen_rect: {screen_rect:?} points"));

        ui.label(format!("max_texture_side: {max_texture_side:?}"));
        if let Some(time) = time {
            ui.label(format!("time: {time:.3} s"));
        } else {
            ui.label("time: None");
        }
        ui.label(format!("predicted_dt: {:.1} ms", 1e3 * predicted_dt));
        ui.label(format!("hovered_files: {}", hovered_files.len()));
        ui.label(format!("dropped_files: {}", dropped_files.len()));
        ui.label(format!("focused: {focused}"));
        ui.label(format!("system_theme: {system_theme:?}"));
        ui.label(format!("safe_area: {safe_area:?}"));
        ui.scope(|ui| {
            ui.set_min_height(150.0);
            ui.label(format!("events: {events:#?}"))
                .on_hover_text("key presses etc");
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::epaint::MarginF32;

    #[test]
    fn append_preserves_latest_specified_safe_area_insets() {
        let original = SafeAreaInsets(MarginF32::same(1.0));
        let replacement = SafeAreaInsets(MarginF32::same(2.0));
        let mut input = RawInput {
            safe_area_insets: Some(original),
            ..Default::default()
        };

        input.append(RawInput::default());
        assert_eq!(input.safe_area_insets, Some(original));

        input.append(RawInput {
            safe_area_insets: Some(replacement),
            ..Default::default()
        });
        assert_eq!(input.safe_area_insets, Some(replacement));

        input.append(RawInput {
            safe_area_insets: Some(SafeAreaInsets::default()),
            ..Default::default()
        });
        assert_eq!(input.safe_area_insets, Some(SafeAreaInsets::default()));
    }
}
