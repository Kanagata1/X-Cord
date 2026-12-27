
use emath::{NumExt as _, easing::Easing};
use epaint::Stroke;

use crate::{
    Grid,
    ecolor::Color32,
    emath::vec2,
    widgets::{DragValue, reset_button},
};

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct Interaction {
    pub interact_radius: f32,

    pub resize_grab_radius_side: f32,

    pub resize_grab_radius_corner: f32,

    pub show_tooltips_only_when_still: bool,

    pub tooltip_delay: f32,

    pub tooltip_grace_time: f32,

    pub selectable_labels: bool,

    pub multi_widget_text_select: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct DelayedHighlight {
    pub delay: f32,

    pub easing: Easing,
}

impl Default for DelayedHighlight {
    fn default() -> Self {
        Self {
            delay: 0.0,
            easing: Easing::QuadraticIn,
        }
    }
}

impl DelayedHighlight {
    pub fn strength(&self, fade_in_time: f32, hover_duration: f32) -> f32 {
        let Self { delay, easing } = *self;
        let t = hover_duration - delay;
        if t < 0.0 {
            0.0
        } else if fade_in_time <= 0.0 {
            1.0
        } else {
            easing.apply((t / fade_in_time).at_most(1.0))
        }
    }

    pub fn fade_stroke(idle: Stroke, highlighted: Stroke, strength: f32) -> Stroke {
        if strength <= 0.0 {
            idle
        } else if idle.is_empty() {
            Stroke::new(highlighted.width, Color32::TRANSPARENT).lerp(highlighted, strength)
        } else {
            idle.lerp(highlighted, strength)
        }
    }

    pub fn ui(&mut self, ui: &mut crate::Ui) {
        let Self { delay, easing } = self;
        ui.horizontal(|ui| {
            ui.label("delay");
            ui.add(
                DragValue::new(delay)
                    .range(0.0..=2.0)
                    .speed(0.01)
                    .suffix(" s"),
            );
            crate::ComboBox::from_id_salt("delayed_highlight_easing")
                .selected_text(format!("{easing:?}"))
                .show_ui(ui, |ui| {
                    for option in Easing::ALL {
                        ui.selectable_value(easing, option, format!("{option:?}"));
                    }
                });
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeOut {
    Instant,

    Animated,
}

impl Default for Interaction {
    fn default() -> Self {
        Self {
            interact_radius: 5.0,
            resize_grab_radius_side: 3.0,
            resize_grab_radius_corner: 10.0,
            show_tooltips_only_when_still: true,
            tooltip_delay: 0.5,
            tooltip_grace_time: 0.2,
            selectable_labels: true,
            multi_widget_text_select: true,
        }
    }
}

impl Interaction {
    pub fn ui(&mut self, ui: &mut crate::Ui) {
        let Self {
            interact_radius,
            resize_grab_radius_side,
            resize_grab_radius_corner,
            show_tooltips_only_when_still,
            tooltip_delay,
            tooltip_grace_time,
            selectable_labels,
            multi_widget_text_select,
        } = self;

        ui.spacing_mut().item_spacing = vec2(12.0, 8.0);

        Grid::new("interaction")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("interact_radius")
                    .on_hover_text("Interact with the closest widget within this radius.");
                ui.add(DragValue::new(interact_radius).range(0.0..=20.0));
                ui.end_row();

                ui.label("resize_grab_radius_side").on_hover_text("Radius of the interactive area of the side of a window during drag-to-resize");
                ui.add(DragValue::new(resize_grab_radius_side).range(0.0..=20.0));
                ui.end_row();

                ui.label("resize_grab_radius_corner").on_hover_text("Radius of the interactive area of the corner of a window during drag-to-resize.");
                ui.add(DragValue::new(resize_grab_radius_corner).range(0.0..=20.0));
                ui.end_row();

                ui.label("Tooltip delay").on_hover_text(
                    "Delay in seconds before showing tooltips after the mouse stops moving",
                );
                ui.add(
                    DragValue::new(tooltip_delay)
                        .range(0.0..=1.0)
                        .speed(0.05)
                        .suffix(" s"),
                );
                ui.end_row();

                ui.label("Tooltip grace time").on_hover_text(
                    "If a tooltip is open and you hover another widget within this grace period, show the next tooltip right away",
                );
                ui.add(
                    DragValue::new(tooltip_grace_time)
                        .range(0.0..=1.0)
                        .speed(0.05)
                        .suffix(" s"),
                );
                ui.end_row();
            });

        ui.checkbox(
            show_tooltips_only_when_still,
            "Only show tooltips if mouse is still",
        );

        ui.horizontal(|ui| {
            ui.checkbox(selectable_labels, "Selectable text in labels");
            if *selectable_labels {
                ui.checkbox(multi_widget_text_select, "Across multiple labels");
            }
        });

        ui.vertical_centered(|ui| reset_button(ui, self, "Reset interaction settings"));
    }
}

#[cfg(test)]
mod delayed_highlight_tests {
    use super::{DelayedHighlight, Easing};

    #[test]
    fn strength() {
        let highlight = DelayedHighlight {
            delay: 0.2,
            easing: Easing::Linear,
        };
        assert_eq!(highlight.strength(0.1, 0.0), 0.0);
        assert_eq!(highlight.strength(0.1, 0.2), 0.0);
        assert!((highlight.strength(0.1, 0.25) - 0.5).abs() < 1e-5);
        assert_eq!(highlight.strength(0.1, 0.3), 1.0);
        assert_eq!(highlight.strength(0.1, 10.0), 1.0);

        assert_eq!(highlight.strength(0.0, 0.2), 1.0);
    }
}
