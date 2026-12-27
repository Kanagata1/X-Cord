use crate::{MessagingUi, design, icons};
impl MessagingUi {
	pub(super) fn reconnecting_banner(&mut self, ui: &mut egui::Ui, first: bool, connecting: bool) {
		let colors = design::palette(ui);
		let label = if connecting {
			format!(
				"{}…",
				crate::i18n::translate("main-restoring-connecting-to-discord")
			)
		} else {
			crate::i18n::translate("reconnecting")
		};
		let action = crate::i18n::translate("reconnect-now");
		let tint = if connecting {
			colors.muted
		} else {
			colors.warning
		};
		let (rect, response) = ui.allocate_exact_size(
			egui::vec2(ui.available_width(), 32.0),
			if connecting {
				egui::Sense::hover()
			} else {
				egui::Sense::click()
			},
		);
		let hovered = !connecting && (response.hovered() || response.has_focus());
		let top = if first { 8 } else { 0 };
		ui.painter().rect_filled(
			rect,
			egui::CornerRadius {
				nw: top,
				ne: top,
				sw: 0,
				se: 0,
			},
			tint.gamma_multiply(if hovered { 0.18 } else { 0.12 }),
		);
		let mut content = ui.new_child(
			egui::UiBuilder::new()
				.max_rect(rect.shrink2(egui::vec2(10.0, 0.0)))
				.layout(egui::Layout::left_to_right(egui::Align::Center)),
		);
		let ui = &mut content;
		ui.spacing_mut().item_spacing.x = 8.0;
		let (mark, _) = ui.allocate_exact_size(egui::vec2(15.0, 15.0), egui::Sense::hover());
		icons::paint(ui.painter(), icons::Icon::Reload, mark, tint);
		ui.add(
			egui::Label::new(design::medium(ui, &label, 12.0).color(tint))
				.truncate()
				.selectable(false),
		);
		if connecting {
			response.widget_info(|| {
				egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), &label)
			});
			return;
		}
		ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
			let color = if hovered {
				colors.warning
			} else {
				colors.warning.gamma_multiply(0.75)
			};
			ui.add(
				egui::Label::new(design::medium(ui, &action, 11.0).color(color))
					.truncate()
					.selectable(false),
			);
		});
		response.widget_info(|| {
			egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &action)
		});
		if response.clicked() {
			self.reconnect_requested = true;
		}
	}

	pub fn diagnostic_info(&self, ctx: &egui::Context) -> String {
		format!(
			"X-Cord {}\nOS: {} ({})\nTheme: {}\nDisplay scale: {:.2}",
			self.build.version,
			std::env::consts::OS,
			std::env::consts::ARCH,
			design::variant().label(),
			ctx.pixels_per_point()
		)
	}
	pub fn copy_diagnostic_info(&mut self, ctx: &egui::Context) {
		ctx.copy_text(self.diagnostic_info(ctx));
	}
}
