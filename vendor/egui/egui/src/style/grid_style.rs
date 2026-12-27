
use crate::{Ui, ecolor::Color32};

use super::table_style::optional_ui;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct GridStyle {
    pub striped: bool,

    pub stripe_fill: Option<Color32>,
}

impl GridStyle {
    pub fn ui(&mut self, ui: &mut Ui) {
        let Self {
            striped,
            stripe_fill,
        } = self;

        let faint_bg_color = ui.visuals().faint_bg_color;

        ui.checkbox(striped, "Striped by default");

        ui.horizontal(|ui| {
            ui.label("Stripe fill");
            optional_ui(ui, stripe_fill, faint_bg_color, |ui, c| {
                ui.color_edit_button_srgba(c);
            });
        });
    }
}
