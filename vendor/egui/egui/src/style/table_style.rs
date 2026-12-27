
use epaint::{CornerRadius, Stroke};

use crate::{Grid, Margin, Ui, ecolor::Color32};

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct TableStyle {
    pub striped: bool,

    pub stripe_fill: Option<Color32>,

    pub header_fill: Color32,

    pub hovered_row_fill: Option<Color32>,

    pub selected_row_fill: Option<Color32>,

    #[doc(alias = "border")]
    pub outer_stroke: Stroke,

    pub corner_radius: CornerRadius,

    pub header_stroke: Stroke,

    pub row_stroke: Stroke,

    pub column_stroke: Stroke,

    pub resize_stroke: Option<Stroke>,

    pub cell_margin: Margin,
}

impl Default for TableStyle {
    fn default() -> Self {
        Self {
            striped: true,
            stripe_fill: None,
            header_fill: Color32::TRANSPARENT,
            hovered_row_fill: None,
            selected_row_fill: None,
            outer_stroke: Stroke::NONE,
            corner_radius: CornerRadius::ZERO,
            header_stroke: Stroke::NONE,
            row_stroke: Stroke::NONE,
            column_stroke: Stroke::NONE,
            resize_stroke: None,
            cell_margin: Margin::symmetric(4, 2),
        }
    }
}

impl TableStyle {
    pub fn ui(&mut self, ui: &mut Ui) {
        let Self {
            striped,
            stripe_fill,
            header_fill,
            hovered_row_fill,
            selected_row_fill,
            outer_stroke,
            corner_radius,
            header_stroke,
            row_stroke,
            column_stroke,
            resize_stroke,
            cell_margin,
        } = self;

        let visuals = ui.visuals().clone();

        ui.checkbox(striped, "Striped by default");

        Grid::new("table_style").num_columns(2).show(ui, |ui| {
            ui.label("Stripe fill");
            optional_ui(ui, stripe_fill, visuals.faint_bg_color, |ui, c| {
                ui.color_edit_button_srgba(c);
            });
            ui.end_row();

            ui.label("Header fill");
            ui.color_edit_button_srgba(header_fill);
            ui.end_row();

            ui.label("Hovered row fill");
            optional_ui(
                ui,
                hovered_row_fill,
                visuals.widgets.hovered.bg_fill,
                |ui, c| {
                    ui.color_edit_button_srgba(c);
                },
            );
            ui.end_row();

            ui.label("Selected row fill");
            optional_ui(ui, selected_row_fill, visuals.selection.bg_fill, |ui, c| {
                ui.color_edit_button_srgba(c);
            });
            ui.end_row();

            ui.label("Outer stroke");
            ui.add(outer_stroke);
            ui.end_row();

            ui.label("Corner radius");
            ui.add(corner_radius);
            ui.end_row();

            ui.label("Header stroke");
            ui.add(header_stroke);
            ui.end_row();

            ui.label("Row stroke");
            ui.add(row_stroke);
            ui.end_row();

            ui.label("Column stroke");
            ui.add(column_stroke);
            ui.end_row();

            ui.label("Resize stroke");
            optional_ui(
                ui,
                resize_stroke,
                visuals.widgets.noninteractive.bg_stroke,
                |ui, stroke| {
                    ui.add(stroke);
                },
            );
            ui.end_row();

            ui.label("Cell margin");
            ui.add(cell_margin);
            ui.end_row();
        });
    }
}

pub(super) fn optional_ui<T: Copy>(
    ui: &mut Ui,
    value: &mut Option<T>,
    default_value: T,
    edit: impl FnOnce(&mut Ui, &mut T),
) {
    ui.horizontal(|ui| {
        let mut set = value.is_some();
        ui.checkbox(&mut set, "")
            .on_hover_text("Unchecked: use the default");
        if set {
            edit(ui, value.get_or_insert(default_value));
        } else {
            *value = None;
            ui.add_enabled_ui(false, |ui| edit(ui, &mut default_value.clone()));
        }
    });
}
