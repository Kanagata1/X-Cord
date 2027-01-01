use super::{
	Command, MessagingUi, State, design,
	icons::{self, Icon},
};
use egui::{Align, Color32, Rect, vec2};
pub(super) fn enabled(ui: &egui::Ui) -> bool {
	(design::matte() || design::liquid(ui)) && ui.ctx().content_rect().width() >= 820.
}
pub(super) fn landscape(ui: &egui::Ui, rect: Rect) {
	if !rect.is_positive() {
		return;
	}
	crate::scene::panorama(ui,rect,14,20,1.,0.78);
	let p = ui.painter();
	p.rect_filled(rect, 20, Color32::from_rgba_unmultiplied(14, 12, 44, 66));
	p.rect_stroke(
		rect,
		20,
		(1., Color32::from_white_alpha(90)),
		egui::StrokeKind::Inside,
	);
}
impl MessagingUi {
	pub(super) fn nova_bar(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		commands: &mut Vec<Command>,
	) {
		let colors = design::palette(ui);
        if crate::deck::side(ui){self.orbit(ui,state,commands);return}
        if matches!(crate::deck::mode(),2..=4) || crate::scene::active() && crate::scene::state()[8]!=0 && crate::workspace::style()[6]!=0{
            self.scene_nav(ui,state,commands);return;
        }
		if crate::workspace::style()[6] == 0
			&& ui.available_width() >= 970.
			&& ui.available_height() >= 420.
		{
			egui::Panel::left("tools-dock")
				.exact_size(68.)
				.resizable(false)
				.show_separator_line(false)
				.frame(egui::Frame::NONE.fill(colors.base))
				.show(ui, |ui| {
					let r = ui.max_rect();
					let at = |y: f32| egui::pos2(r.center().x, r.top() + y);
					self.brand(ui,Rect::from_center_size(at(32.),vec2(40.,40.)),state);
                    self.mio_button(ui,Rect::from_center_size(at(if r.height()>=460.{315.}else{291.}),vec2(41.,41.)));
                    ui.painter().hline(
						r.center().x - 15.0..=r.center().x + 15.,
						r.top() + 66.,
						(1., colors.border),
					);
					for (n, (icon, label, y, on)) in [
						(
							Icon::Inbox,
							"Диалоги",
							99.,
							self.guild.is_none() && !self.nova_servers,
						),
						(
							Icon::People,
							"Серверы",
							153.,
							self.nova_servers || self.guild.is_some(),
						),
						(Icon::Search, "Быстрый поиск", 207., self.search.open),
						(Icon::Soundboard, "Саундпад", if r.height()>=460.{261.}else{250.}, self.pad.open),
						(
							Icon::Palette,
							"Оформление",
							r.height() - 85.,
							self.studio_open,
						),
						(
							Icon::Gear,
							"Настройки",
							r.height() - 38.,
							self.settings.open,
						),
					]
					.into_iter()
					.enumerate()
					{
						let face = Rect::from_center_size(at(y), vec2(44., 44.));
						let hit = ui.interact(
							face,
							ui.scope_id().with(("dock", n)),
							egui::Sense::click(),
						);
						let hot = hit.hovered() || hit.has_focus();
						let radius = crate::workspace::style()[2];
						if on || hot {
							ui.painter().rect_filled(
								face,
								radius,
								if on { colors.selected } else { colors.hover },
							);
						}
						if on {
							ui.painter().rect_filled(
								Rect::from_center_size(
									egui::pos2(r.left() + 2., face.center().y),
									vec2(4., 22.),
								),
								2,
								colors.accent,
							);
						}
						let size = 23. * f32::from(crate::workspace::style()[4]) / 100.;
						icons::paint(
							ui.painter(),
							icon,
							Rect::from_center_size(face.center(), vec2(size, size)),
							if on || hot {
								colors.text_strong
							} else {
								colors.muted
							},
						);
						hit.widget_info(|| {
							egui::WidgetInfo::labeled(egui::Role::Button, true, label)
						});
						if hit.on_hover_text(label).clicked() {
							match n {
								0 => {
									self.nova_servers = false;
									if self.guild.is_some() {
										self.open_home(state, commands)
									}
								}
								1 => self.nova_servers = !self.nova_servers,
								2 => self.switcher.open(ui.ctx()),
								3 => self.pad.open = true,
								4 => {self.studio_tab=5;self.studio_open = !self.studio_open;self.mio_open=false;},
								_ => self.settings.open = true,
							}
						}
					}
				});
			return;
		}
		(if crate::workspace::style()[6] == 3 {egui::Panel::bottom("nova-nav-bottom")} else {egui::Panel::top("nova-nav")})
			.exact_size(62.)
			.show_separator_line(false)
			.frame(egui::Frame::NONE.fill(colors.base))
			.show(ui, |ui| {
				let rect = ui.max_rect().shrink2(vec2(18., 5.));
				let center = rect.center();
				let brand =
					Rect::from_center_size(rect.left_center() + vec2(19., 0.), vec2(38., 38.));
				self.brand(ui,brand,state);
				ui.painter().text(
					brand.right_center() + vec2(10., 0.),
					egui::Align2::LEFT_CENTER,
					"X-Cord",
					egui::FontId::proportional(21.),
					colors.text_strong,
				);
				let nav = Rect::from_center_size(center-vec2((844.-rect.width()).clamp(0.,35.),0.), vec2(450., 48.));
				design::glass_card(ui, nav, false, false, false);
				let mut row = ui.new_child(
					egui::UiBuilder::new()
						.max_rect(nav.shrink(4.))
						.layout(egui::Layout::left_to_right(Align::Center)),
				);
				row.spacing_mut().item_spacing.x = 5.;
				for (i, (icon, label)) in [
					(Icon::Inbox, "Диалоги"),
					(Icon::People, "Серверы"),
					(Icon::Soundboard, "Саундпад"),
				]
				.into_iter()
				.enumerate()
				{
					let (r, response) =
						row.allocate_exact_size(vec2(144., 40.), egui::Sense::click());
					let selected = match i {
						0 => !self.pad.open && !self.nova_servers && self.guild.is_none(),
						1 => !self.pad.open && (self.nova_servers || self.guild.is_some()),
						_ => self.pad.open,
					};
					if selected || response.hovered() {
						design::glass_card(&row, r, response.hovered(), selected, false)
					}
					let color = if selected || response.hovered() {
						colors.text_strong
					} else {
						colors.text
					};
					icons::paint(
						row.painter(),
						icon,
						Rect::from_center_size(r.left_center() + vec2(25., 0.), vec2(20., 20.)),
						color,
					);
					row.painter().text(
						r.left_center() + vec2(44., 0.),
						egui::Align2::LEFT_CENTER,
						label,
						egui::FontId::proportional(15.),
						color,
					);
					if response.clicked() {
						match i {
							0 => {
								self.nova_servers = false;
								if self.guild.is_some() {
									self.open_home(state, commands)
								}
							}
							1 => self.nova_servers = !self.nova_servers,
							_ => self.pad.open = true,
						}
					}
				}
				self.mio_button(ui,Rect::from_center_size(rect.right_center()-vec2(164.,0.),vec2(38.,38.)));
                let mut tools = ui.new_child(
					egui::UiBuilder::new()
						.max_rect(rect.with_min_x(rect.right() - 146.))
						.layout(egui::Layout::right_to_left(Align::Center)),
				);
				if icons::button(&mut tools, Icon::Gear, 38., "Настройки").clicked() {
					self.settings.open = true;
				}
				if icons::button(&mut tools, Icon::Palette, 38., "Оформление").clicked() {
					self.studio_tab=5;self.studio_open = !self.studio_open;self.mio_open=false;
				}
				if icons::button(&mut tools, Icon::Search, 38., "Поиск").clicked() {
					self.switcher.open(ui.ctx());
				}
			});
	}
}
