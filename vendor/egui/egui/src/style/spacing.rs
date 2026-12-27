
use crate::{
    Grid, Margin,
    emath::{Rect, Vec2, pos2, vec2},
    widgets::{DragValue, Widget, reset_button},
};

use super::ScrollStyle;

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct Spacing {
    pub item_spacing: Vec2,

    pub window_margin: Margin,

    pub button_padding: Vec2,

    pub menu_margin: Margin,

    pub indent: f32,

    pub interact_size: Vec2, // TODO(emilk): rename min_interact_size ?

    pub slider_width: f32,

    pub slider_rail_height: f32,

    pub combo_width: f32,

    pub text_edit_width: f32,

    pub extra_text_line_spacing: f32,

    pub icon_width: f32,

    pub icon_width_inner: f32,

    pub icon_spacing: f32,

    pub default_area_size: Vec2,

    pub tooltip_width: f32,

    pub menu_width: f32,

    pub menu_spacing: f32,

    pub indent_ends_with_horizontal_line: bool,

    pub combo_height: f32,

    pub scroll: ScrollStyle,
}

impl Spacing {
    pub fn icon_rectangles(&self, rect: Rect) -> (Rect, Rect) {
        let icon_width = self.icon_width;
        let big_icon_rect = Rect::from_center_size(
            pos2(rect.left() + icon_width * 0.5, rect.center().y),
            vec2(icon_width, icon_width),
        );

        let small_icon_rect =
            Rect::from_center_size(big_icon_rect.center(), Vec2::splat(self.icon_width_inner));

        (small_icon_rect, big_icon_rect)
    }
}

impl Default for Spacing {
    fn default() -> Self {
        Self {
            item_spacing: vec2(8.0, 4.0),
            window_margin: Margin::same(6),
            menu_margin: Margin::same(6),
            button_padding: vec2(8.0, 2.0),
            indent: 18.0, // match checkbox/radio-button with `button_padding.x + icon_width + icon_spacing`
            interact_size: vec2(40.0, 20.0),
            slider_width: 100.0,
            slider_rail_height: 8.0,
            combo_width: 100.0,
            text_edit_width: 280.0,
            extra_text_line_spacing: 0.0,
            icon_width: 14.0,
            icon_width_inner: 8.0,
            icon_spacing: 4.0,
            default_area_size: vec2(600.0, 400.0),
            tooltip_width: 500.0,
            menu_width: 400.0,
            menu_spacing: 2.0,
            combo_height: 200.0,
            scroll: Default::default(),
            indent_ends_with_horizontal_line: false,
        }
    }
}

impl Spacing {
    pub fn ui(&mut self, ui: &mut crate::Ui) {
        let Self {
            item_spacing,
            window_margin,
            menu_margin,
            button_padding,
            indent,
            interact_size,
            slider_width,
            slider_rail_height,
            combo_width,
            text_edit_width,
            extra_text_line_spacing,
            icon_width,
            icon_width_inner,
            icon_spacing,
            default_area_size,
            tooltip_width,
            menu_width,
            menu_spacing,
            indent_ends_with_horizontal_line,
            combo_height,
            scroll,
        } = self;

        Grid::new("spacing").num_columns(2).show(ui, |ui| {
            ui.label("Item spacing");
            ui.add(two_drag_values(item_spacing, 0.0..=20.0));
            ui.end_row();

            ui.label("Window margin");
            ui.add(window_margin);
            ui.end_row();

            ui.label("ScrollArea margin");
            scroll.content_margin.ui(ui);
            ui.end_row();

            ui.label("Menu margin");
            ui.add(menu_margin);
            ui.end_row();

            ui.label("Button padding");
            ui.add(two_drag_values(button_padding, 0.0..=20.0));
            ui.end_row();

            ui.label("Interact size")
                .on_hover_text("Minimum size of an interactive widget");
            ui.add(two_drag_values(interact_size, 4.0..=60.0));
            ui.end_row();

            ui.label("Indent");
            ui.add(DragValue::new(indent).range(0.0..=100.0));
            ui.end_row();

            ui.label("Slider width");
            ui.add(DragValue::new(slider_width).range(0.0..=1000.0));
            ui.end_row();

            ui.label("Slider rail height");
            ui.add(DragValue::new(slider_rail_height).range(0.0..=50.0));
            ui.end_row();

            ui.label("ComboBox width");
            ui.add(DragValue::new(combo_width).range(0.0..=1000.0));
            ui.end_row();

            ui.label("Default area size");
            ui.add(two_drag_values(default_area_size, 0.0..=1000.0));
            ui.end_row();

            ui.label("TextEdit width");
            ui.add(DragValue::new(text_edit_width).range(0.0..=1000.0));
            ui.end_row();

            ui.label("Extra text line spacing");
            ui.add(DragValue::new(extra_text_line_spacing).range(0.0..=20.0));
            ui.end_row();

            ui.label("Tooltip wrap width");
            ui.add(DragValue::new(tooltip_width).range(0.0..=1000.0));
            ui.end_row();

            ui.label("Default menu width");
            ui.add(DragValue::new(menu_width).range(0.0..=1000.0));
            ui.end_row();

            ui.label("Menu spacing")
                .on_hover_text("Horizontal spacing between menus");
            ui.add(DragValue::new(menu_spacing).range(0.0..=10.0));
            ui.end_row();

            ui.label("Checkboxes etc");
            ui.vertical(|ui| {
                ui.add(
                    DragValue::new(icon_width)
                        .prefix("outer icon width:")
                        .range(0.0..=60.0),
                );
                ui.add(
                    DragValue::new(icon_width_inner)
                        .prefix("inner icon width:")
                        .range(0.0..=60.0),
                );
                ui.add(
                    DragValue::new(icon_spacing)
                        .prefix("spacing:")
                        .range(0.0..=10.0),
                );
            });
            ui.end_row();
        });

        ui.checkbox(
            indent_ends_with_horizontal_line,
            "End indented regions with a horizontal separator",
        );

        ui.horizontal(|ui| {
            ui.label("Max height of a combo box");
            ui.add(DragValue::new(combo_height).range(0.0..=1000.0));
        });

        ui.collapsing("Scroll Area", |ui| {
            scroll.ui(ui);
        });

        ui.vertical_centered(|ui| reset_button(ui, self, "Reset spacing"));
    }
}

// TODO(emilk): improve and standardize
fn two_drag_values(value: &mut Vec2, range: core::ops::RangeInclusive<f32>) -> impl Widget + '_ {
    move |ui: &mut crate::Ui| {
        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(&mut value.x)
                    .range(range.clone())
                    .prefix("x: "),
            );
            ui.add(
                DragValue::new(&mut value.y)
                    .range(range.clone())
                    .prefix("y: "),
            );
        })
        .response
    }
}
