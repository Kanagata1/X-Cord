//! Ready-made visual combinations, plus account-scoped chat overrides.
use super::{
	MessagingUi,
	design::{self, mix},
	icons::{self, Icon},
	motion, scene, spectrum,
};
use egui::{Align2, Color32 as C, FontId, Rect, StrokeKind, Ui, vec2};
use model::{ChannelLook, Spectrum};
const MAX_PERSONAL: usize = 24;
const PALETTES: [(&str, [u32; 4]); 18] = [
	("Спектр", [0x29efeb, 0x6844ff, 0xff3d9d, 0xffbf47]),
	("Глитч", [0x5bddff, 0x1962f1, 0xb32aff, 0xff4872]),
	("Фарфор", [0x00b8a0, 0x1183b6, 0xff9979, 0xffc94b]),
	("Аркада", [0x23edff, 0x5838ff, 0xff299a, 0xffcf61]),
	("Пастила", [0xff788d, 0xffaf63, 0xea81e3, 0x9186ff]),
	("Мята", [0x51e9b5, 0x1772cc, 0x393dc4, 0xa18cff]),
	("Шафран", [0xffbd66, 0xff5d3b, 0xcd2e5e, 0x511e88]),
	("Лайм", [0xc0e963, 0x26a67e, 0x096657, 0x254751]),
	("Кобальт", [0x8dbbff, 0x2868ff, 0x2d1fbe, 0x8459ff]),
	("Серебро", [0xefeff4, 0x8d99af, 0x475366, 0xf5ebff]),
	("Фуксия", [0xff8ad1, 0xfb2782, 0xa035f9, 0x6463ff]),
	("Циан", [0x72ffff, 0x2be3cb, 0x0d98cd, 0x0449b5]),
	("Эквалайзер", [0x72efff, 0x6465fb, 0xda64ff, 0xffad73]),
	("Плиссе", [0xffbd9c, 0xff7c97, 0xbc4d8c, 0x58489a]),
	("Контур", [0x65ffbf, 0x16bfc8, 0x3473d9, 0x9560ff]),
	("Витраж", [0x72ffff, 0x00c5e1, 0x3764c8, 0x8353ff]),
	("Оптика", [0x9fe5ff, 0x6465fb, 0xb870ff, 0xf5ace4]),
	("Резонанс", [0xffc97e, 0xff6536, 0xe23559, 0x8e4249]),
];
fn palette(i: usize) -> [[u8; 3]; 4] {
	PALETTES[i]
		.1
		.map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
fn swatch(n: u8) -> usize {
	match n {
		1 => 6,
		2 => 5,
		3 => 8,
		4 => 1,
		5 => 2,
		8 => 3,
		9 => 4,
		10..=15 => usize::from(n) + 2,
		_ => 0,
	}
}
pub(super) fn default_colors(n: u8) -> [C; 4] {
	palette(swatch(n)).map(|[r, g, b]| C::from_rgb(r, g, b))
}
pub(super) const NAMES: [&str; 16] = [
	"Без фона",
	"Постер",
	"Карбон",
	"Бумага",
	"Глитч",
	"Фарфор",
	"Призма",
	"Спектр",
	"Аркада",
	"Зефир",
	"Эквалайзер",
	"Плиссе",
	"Контур",
	"Витраж",
	"Оптика",
	"Резонанс",
];
pub(super) const ORDER: [u8; 15] = [14, 15, 10, 11, 13, 12, 6, 7, 4, 5, 8, 9, 2, 1, 3];

fn recipe(n: u8) -> ([u8; 11], Spectrum) {
	let mut color = Spectrum {
		stops: palette(swatch(n)),
		..Default::default()
	};
	let scene = match n {
		10..=15 => {
			let i = usize::from(n - 10);
			color.flow = [55, 46, 54, 49, 32, 32][i];
			color.density = [76, 79, 80, 74, 84, 82][i];
			color.edge = [64, 40, 52, 55, 47, 38][i];
			color.tint = [39, 44, 40, 47, 35, 29][i];
			color.align_own = matches!(n, 11 | 13);
			[
				n,
				[94, 86, 92, 93, 99, 97][i],
				[0, 0, 2, 6, 6, 5][i],
				52,
				44,
				1,
				[1, 2, 1, 1, 1, 1][i],
				[22, 24, 16, 24, 21, 17][i],
				1,
				1,
				1,
			]
		}
		6 => {
			color.edge = 89;
			color.density = 64;
			color.tint = 52;
			[6, 83, 4, 34, 41, 1, 1, 23, 1, 1, 1]
		}
		7 => {
			color.edge = 93;
			color.tint = 80;
			color.flow = 52;
			[7, 94, 4, 29, 30, 1, 1, 22, 1, 1, 1]
		}
		4 => {
			color.tint = 38;
			color.edge = 56;
			[4, 71, 3, 68, 61, 1, 1, 15, 1, 1, 1]
		}
		5 => {
			color.align_own = true;
			color.tint = 30;
			color.density = 96;
			[5, 78, 0, 55, 47, 1, 1, 26, 1, 1, 1]
		}
		8 => {
			color.pattern = 1;
			color.tint = 61;
			color.edge = 82;
			[8, 93, 0, 44, 28, 1, 2, 4, 1, 1, 1]
		}
		9 => {
			color.flow = 48;
			color.align_own = true;
			color.tint = 52;
			color.density = 90;
			[9, 95, 0, 50, 45, 1, 1, 24, 1, 1, 1]
		}
		2 => [2, 62, 2, 48, 35, 1, 1, 19, 1, 1, 1],
		1 => [1, 54, 1, 55, 47, 1, 1, 18, 1, 1, 1],
		_ => [3, 56, 4, 25, 24, 0, 3, 12, 1, 0, 1],
	};
	(scene, color)
}
fn sub(ui: &mut Ui, label: &str) {
	ui.add_space(9.);
	ui.label(design::semibold(ui, label, 16.));
	ui.add_space(3.);
}

impl MessagingUi {
	pub(super) fn inbox_filters(&mut self, ui: &mut egui::Ui) -> (usize, bool) {
		use super::icons::{self, Icon};
		use egui::{FontId, Rect, Sense, StrokeKind, vec2};
		let p = design::palette(ui);
		let entries = [
			(Icon::Inbox, "Все", "Все диалоги"),
			(Icon::MarkUnread, "Новые", "Непрочитанные"),
			(Icon::Pin, "Закрепы", "Закреплённые диалоги"),
			(Icon::Pencil, "Черновики", "Черновики"),
		];
		let width = ui.available_width();
		let (bar, rack) = ui.allocate_exact_size(vec2(width, 39.), Sense::hover());
		let mut next = self.dm_filter;
		let plus = Rect::from_center_size(bar.right_center() - vec2(17., 0.), vec2(34., 34.));
		let add = ui.interact(plus, rack.id.with("compose"), Sense::click());
		let title = crate::i18n::translate("new-message-title");
		add.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &title));
		let ink = if add.hovered() || add.has_focus() {
			p.text_strong
		} else {
			p.text
		};
		ui.painter()
			.rect_filled(plus, 10, if add.hovered() { p.selected } else { p.raised });
		icons::paint(ui.painter(), Icon::Plus, plus.shrink(7.), ink);
		if add.has_focus() {
			ui.painter()
				.rect_stroke(plus, 10, (1.5, ink), StrokeKind::Inside);
		}
		let compose = add
			.on_hover_cursor(egui::CursorIcon::PointingHand)
			.on_hover_text(title)
			.clicked();

		// Slots stay put when switching folders. Prefer four plain text labels;
		// at small widths retain the first two, then fall back to icons.
		let space = (width - 40.).max(0.);
		let font = FontId::new(13., design::semibold_family(ui.ctx()));
		let labels = entries.map(|(_, label, _)| {
			ui.painter()
				.layout_no_wrap(label.into(), font.clone(), egui::Color32::WHITE)
		});
		let mut widths = labels.each_ref().map(|g| g.size().x + 14.);
		let total = widths.iter().sum::<f32>();
		if total > space {
			widths = if space >= 171. {
				[42., 59., 35., 35.]
			} else {
				[space / 4.; 4]
			};
		}
		let padding = (space - widths.iter().sum::<f32>()).max(0.) / 4.;
		let mut x = bar.left();
		for (i, (icon, _, desc)) in entries.into_iter().enumerate() {
			let on = self.dm_filter == i;
			let w = widths[i] + padding;
			let r = Rect::from_min_size(egui::pos2(x, bar.top()), vec2(w, bar.height()));
			x += w;
			let hit = ui.interact(r, rack.id.with(i), Sense::click());
			let face = r.shrink2(vec2(1., 3.));
			if hit.hovered() || on {
				let color = if on {
					design::mix(p.selected, p.accent, 0.18)
				} else {
					p.hover
				};
				ui.painter().rect_filled(face, 9, color);
			}
			if hit.has_focus() {
				ui.painter()
					.rect_stroke(face, 9, (1.5, p.text_strong), StrokeKind::Inside);
			}
			let color = if on || hit.hovered() {
				p.text_strong
			} else {
				p.text
			};
			let size = labels[i].size();
			if size.x + 8. <= w && (i < 2 || total <= space) {
				ui.painter().galley_with_override_text_color(
					r.center() - size * 0.5,
					labels[i].clone(),
					color,
				);
			} else {
				icons::paint(
					ui.painter(),
					icon,
					Rect::from_center_size(r.center(), vec2(18., 18.)),
					color,
				);
			}
			hit.widget_info(|| {
				egui::WidgetInfo::selected(egui::Role::Tab, ui.is_enabled(), on, desc)
			});
			if hit
				.on_hover_text(desc)
				.on_hover_cursor(egui::CursorIcon::PointingHand)
				.clicked()
			{
				next = i;
			}
		}
		if self.dm_filter != next {
			self.dm_filter = next;
			ui.ctx().request_repaint();
		}
		ui.add_space(3.);
		(next, compose)
	}
	pub(super) fn personal_index(&self) -> Option<usize> {
		let (owner, id) = self.scene_target?;
		self.chat_looks
			.iter()
			.position(|v| v.owner == owner && v.channel == id)
	}
	pub(super) fn sync_backdrop(&self) {
		if let Some(i) = self.personal_index() {
			let v = self.chat_looks[i];
			scene::sync(Some(v.scene));
			spectrum::sync(v.spectrum);
		} else {
			scene::sync(self.scene);
			spectrum::sync(self.spectrum.unwrap_or_default());
		}
	}
	pub(super) fn update_backdrop(&mut self, s: [u8; 11], color: Spectrum) {
		if let Some(i) = self.personal_index() {
			self.chat_looks[i].scene = s;
			self.chat_looks[i].spectrum = color;
		} else {
			self.scene = Some(s);
			self.spectrum = Some(color);
		}
		self.sync_backdrop();
	}
	fn personal_toggle(&mut self, on: bool) {
		if let Some(i) = self.personal_index() {
			if !on {
				self.chat_looks.remove(i);
			}
		} else if on
			&& self.chat_looks.len() < MAX_PERSONAL
			&& let Some((owner, channel)) = self.scene_target
		{
			self.chat_looks.push(ChannelLook {
				owner,
				channel,
				scene: scene::state(),
				spectrum: spectrum::get(),
			});
		}
		self.sync_backdrop();
	}
	pub(super) fn personal_options(&mut self, ui: &mut Ui) {
		if self.scene_target.is_none() {
			return;
		}
		let current = self.personal_index().is_some();
		let mut on = current;
		if !on && self.chat_looks.len() >= MAX_PERSONAL {
			ui.label(
				"Сохранено 24 фона. Выключите отдельный фон в другом чате, чтобы освободить место.",
			);
			return;
		}
		design::switch(
			ui,
			"Свой фон для этого чата",
			Some(if on {
				"Фон и палитра только здесь. Выключите, чтобы вернуть общие."
			} else {
				"Включите перед выбором фона и цветов."
			}),
			&mut on,
		);
		if on != current {
			self.personal_toggle(on);
			ui.ctx().request_repaint();
		}
	}
	pub(super) fn material(&mut self, ui: &mut Ui) {
		let glass = design::built_in_glass();
		if let Some(n) = design::segmented(ui, &["Матовый", "Liquid Glass"], glass as usize)
		{
			self.glass_disabled &= !(design::GLASS_OFF | design::LEGACY_GLASS);
			if n == 1 {
				self.glass_disabled |= design::LEGACY_GLASS;
			}
			design::set_glass_disabled(self.glass_disabled);
			design::apply(ui.ctx());
			ui.ctx().request_repaint();
		}
		if design::built_in_glass() {
			let mut v = self.glass_style.unwrap_or(design::GLASS_DEFAULT);
			if design::slider_row(ui, "Плотность стекла", None, &mut v[10], 0..=160, "").changed()
			{
				self.glass_style = Some(v);
				design::set_glass_style(self.glass_style);
			}
		}
	}
	pub fn apply_collection(&mut self, n: u8, ctx: &egui::Context) {
		if !ORDER.contains(&n) {
			return;
		}
		let (mut s, spec) = recipe(n);
		// None is a pre-0.7.1 profile. A mixed effect outside Optics was
		// always a manual selection there. New profiles record this explicitly.
		if let Some(i) = self.personal_index() {
			s[2..5].copy_from_slice(&self.chat_looks[i].scene[2..5]);
		} else if let Some(previous) = self.scene
			&& self
				.custom_weather
				.unwrap_or(previous[2] == 6 && previous[0] != 14)
		{
			s[2..5].copy_from_slice(&previous[2..5]);
			self.custom_weather = Some(true);
		} else {
			self.custom_weather = Some(false);
		}
		let (theme, nav, light) = match n {
			4 => (5, 0, false),
			5 => (1, 2, true),
			6 => (4, 1, false),
			7 => (3, 3, false),
			8 => (7, 0, false),
			9 => (3, 1, true),
			10 => (4, 1, false),
			11 => (3, 1, false),
			12 => (5, 0, false),
			13 => (4, 3, false),
			14 => (3, 1, false),
			15 => (5, 2, false),
			2 => (5, 2, false),
			3 => (6, 1, false),
			_ => (3, 1, false),
		};
		self.choose_workspace(theme, ctx);
		let mut style = super::workspace::style();
		style[6] = nav;
		style[5] = s[5];
		style[2] = s[7].min(22);
		if n == 8 {
			style[3] = 2;
		}
		self.workspace_style = Some(style);
		let mut chat = super::studio::look(self.nova_chat);
		chat[9] = 1;
		chat[5] = u8::from(n == 8);
		chat[3] = if n == 3 { 72 } else { 97 };
		chat[2] = if n == 8 { 3 } else { 6 };
		self.nova_chat = Some(chat);
		self.reading_preferences.compact_messages = false;
		self.update_backdrop(s, spec);
		if n == 6 {
			let mut glass = self.glass_style.unwrap_or(design::GLASS_DEFAULT);
			glass[10] = 102;
			self.glass_style = Some(glass);
			design::set_glass_style(self.glass_style);
		}
		if n == 4 {
			self.primary_color = Some([85, 107, 237]);
		}
		if n == 5 {
			self.primary_color = Some([17, 132, 147]);
		}
		if n == 7 {
			self.primary_color = Some([112, 80, 213]);
		}
		if n == 8 {
			self.primary_color = Some([207, 44, 132]);
		}
		if n == 9 {
			self.primary_color = Some([187, 65, 123]);
		}
		if (10..=15).contains(&n) {
			self.primary_color = Some(
				[
					[106, 82, 216],
					[193, 65, 112],
					[21, 137, 123],
					[34, 112, 203],
					[104, 94, 219],
					[198, 68, 42],
				][usize::from(n - 10)],
			);
		}
		self.focus_chat = false;
		self.sync_workspace_style();
		design::set_primary_color(self.primary_color);
		ctx.set_theme(if light {
			egui::ThemePreference::Light
		} else {
			egui::ThemePreference::Dark
		});
		design::apply(ctx);
		ctx.request_repaint();
	}
	pub(super) fn collection_tabs(&mut self, ui: &mut Ui) {
		let current = match self.studio_tab {
			5 => 0,
			6 => 1,
			_ => 2,
		};
		let p = design::palette(ui);
		let w = ui.available_width();
		let (r, rack) = ui.allocate_exact_size(vec2(w, 46.), egui::Sense::hover());
		ui.painter().rect_filled(r, 16, p.base);
		let t = ui.ctx().animate_value_with_time(
			rack.id.with("active"),
			current as f32,
			motion::time(ui.ctx(), 0.20),
		);
		let width = w / 3.;
		let sel =
			Rect::from_min_size(r.min + vec2(t * width, 0.), vec2(width, r.height())).shrink(3.);
		let colors = spectrum::colors();
		ui.painter().add(spectrum::lacquer(
			sel,
			12.,
			colors.map(|c| mix(p.selected, c, 0.15)),
			1.,
			0.07,
		));
		ui.painter().add(spectrum::rim(sel, 12., 1., colors, 0.84));
		for (i, (tab, title)) in [(5, "Образы"), (6, "Интерфейс"), (4, "Настроить")]
			.into_iter()
			.enumerate()
		{
			let tile =
				Rect::from_min_size(r.min + vec2(i as f32 * width, 0.), vec2(width, r.height()));
			let hit = ui.interact(tile, rack.id.with(i), egui::Sense::click());
			hit.widget_info(|| {
				egui::WidgetInfo::selected(egui::Role::Tab, ui.is_enabled(), current == i, title)
			});
			ui.painter().text(
				tile.center(),
				Align2::CENTER_CENTER,
				title,
				FontId::new(
					if w < 300. { 12. } else { 14. },
					design::semibold_family(ui.ctx()),
				),
				if current == i || hit.hovered() {
					p.text_strong
				} else {
					p.text
				},
			);
			if hit.has_focus() {
				ui.painter().rect_stroke(
					tile.shrink(2.),
					12,
					(1., p.text_strong),
					StrokeKind::Inside,
				);
			}
			if hit
				.on_hover_cursor(egui::CursorIcon::PointingHand)
				.clicked()
				&& current != i
			{
				self.studio_tab = tab;
				ui.ctx().request_repaint();
			}
		}
		ui.add_space(8.);
	}
	pub(super) fn collection(&mut self, ui: &mut Ui) {
		let p = design::palette(ui);
		self.my_looks(ui);
		let undo = egui::Id::unique("previous-workspace")
			.with(self.personal_index().and(self.scene_target));
		let current = self.capture_look(ui.ctx());
		let compact = self.reading_preferences.compact_messages;
		ui.horizontal(|ui| {
			ui.label(design::semibold(ui, "Готовые образы", 17.));
			if let Some((before, was_compact)) =
				ui.data(|d| d.get_temp::<(model::SavedAppearance, bool)>(undo))
				&& ui
					.button("Сравнить")
					.on_hover_text("Вернуть предыдущий образ. Повторный клик поменяет их местами.")
					.clicked()
			{
				ui.data_mut(|d| d.insert_temp(undo, (current, compact)));
				self.load_look(ui.ctx(), before);
				self.reading_preferences.compact_messages = was_compact;
			}
		});
		ui.label(
			egui::RichText::new(if self.personal_index().is_some() {
				"Фон только для этого чата. Панели и тема для всех."
			} else {
				"Меняют фон, панели и расположение чатов."
			})
			.color(p.muted)
			.size(13.),
		);
		ui.add_space(6.);
		if let Some(n) = tiles(ui, true) {
			ui.data_mut(|d| d.insert_temp(undo, (current, compact)));
			self.apply_collection(n, ui.ctx());
		}
		ui.add_space(6.);
		if ui.button("Настроить цвета, фон и движение").clicked() {
			self.studio_tab = 4;
		}
	}
}
pub(super) fn tiles(ui: &mut Ui, full: bool) -> Option<u8> {
	let w = ui.available_width();
	let columns: usize = if w >= 430. { 3 } else { 2 };
	let h = if full { 96. } else { 68. };
	let gap = 8.;
	let width = (w - gap * (columns - 1) as f32) / columns as f32;
	let count = if full { ORDER.len() } else { ORDER.len() + 1 };
	let rows = count.div_ceil(columns);
	let (grid, id) =
		ui.allocate_exact_size(vec2(w, (gap + h) * rows as f32 - gap), egui::Sense::hover());
	let p = design::palette(ui);
	let mut result = None;
	for i in 0..count {
		let n = ORDER.get(i).copied().unwrap_or(0);
		let pos = grid.min
			+ vec2(
				(i % columns) as f32 * (width + gap),
				(i / columns) as f32 * (h + gap),
			);
		let r = Rect::from_min_size(
			pos,
			vec2(
				if full && i == count - 1 && columns == 2 {
					w
				} else {
					width
				},
				h,
			),
		);
		let hit = ui.interact(r, id.id.with(n), egui::Sense::click());
		let title = NAMES[n as usize];
		let chosen = scene::state()[0] == n;
		hit.widget_info(|| {
			egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), chosen, title)
		});
		let hot = ui.ctx().animate_bool_with_time(
			hit.id.with("art"),
			hit.hovered(),
			motion::time(ui.ctx(), 0.14),
		);
		if hit
			.on_hover_cursor(egui::CursorIcon::PointingHand)
			.clicked()
		{
			result = Some(n);
		}
		if !ui.is_rect_visible(r) {
			continue;
		}
		let r = r.shrink(1. - hot);
		let colors = default_colors(n);
		ui.painter().rect_filled(r, 14, p.base);
		let art = if full {
			r.with_max_y(r.bottom() - 31.)
		} else {
			r
		};
		if n != 0 {
			scene::panorama(ui, art, n, 12, 1., 0.69);
		}
		let text = if full {
			let y = r.bottom() - 16.;
			for j in 0..if width > 167. || title.chars().count() < 11 {
				4
			} else {
				0
			} {
				ui.painter().circle_filled(
					egui::pos2(r.right() - 13. - j as f32 * 8., y),
					4.,
					colors[3 - j],
				);
			}
			egui::pos2(r.left() + 9., y)
		} else {
			let label = Rect::from_min_size(
				r.left_bottom() + vec2(4., -25.),
				vec2((width - 10.).min(127.), 21.),
			);
			ui.painter().rect_filled(label, 8, C::from_black_alpha(182));
			label.left_center() + vec2(6., 0.)
		};
		ui.painter().text(
			text,
			Align2::LEFT_CENTER,
			title,
			FontId::new(
				if full && width >= 160. { 13. } else { 12. },
				design::semibold_family(ui.ctx()),
			),
			if full { p.text_strong } else { C::WHITE },
		);
		if chosen {
			ui.painter().add(spectrum::rim(r, 14., 1.9, colors, 1.));
			let at = art.right_top() + vec2(-16., 16.);
			ui.painter().circle_filled(at, 10., C::WHITE);
			icons::paint(
				ui.painter(),
				Icon::Check,
				Rect::from_center_size(at, vec2(14., 14.)),
				C::BLACK,
			);
		} else {
			ui.painter().rect_stroke(
				r,
				14,
				(1., mix(p.border, p.text_strong, hot * 0.60)),
				StrokeKind::Inside,
			);
		}
	}
	result
}
pub(super) fn canvas_settings(ui: &mut Ui, s: &mut [u8; 11], v: &mut Spectrum) {
	sub(ui, "Палитра");
	let c = v.stops.map(|[r, g, b]| C::from_rgb(r, g, b));
	let w = ui.available_width();
	let (gradient, _) = ui.allocate_exact_size(vec2(w, 30.), egui::Sense::hover());
	ui.painter()
		.add(spectrum::lacquer(gradient, 10., c, 1., 0.18));
	ui.add_space(5.);
	let (r, strip) = ui.allocate_exact_size(vec2(w, 98.), egui::Sense::hover());
	let step = (w + 6.) / 6.;
	for (i, (name, _)) in PALETTES.iter().enumerate() {
		let box_r = Rect::from_min_size(
			r.min + vec2((i % 6) as f32 * step, (i / 6) as f32 * 34.),
			vec2(step - 6., 28.),
		);
		let hit = ui.interact(box_r, strip.id.with(i), egui::Sense::click());
		let colors = palette(i);
		ui.painter().add(spectrum::lacquer(
			box_r,
			8.,
			colors.map(|[r, g, b]| C::from_rgb(r, g, b)),
			1.,
			0.14,
		));
		if v.stops == colors || hit.has_focus() {
			ui.painter().rect_stroke(
				box_r,
				8,
				(2., design::palette(ui).text_strong),
				StrokeKind::Inside,
			);
		}
		hit.widget_info(|| {
			egui::WidgetInfo::selected(
				egui::Role::RadioButton,
				ui.is_enabled(),
				v.stops == colors,
				*name,
			)
		});
		if hit
			.on_hover_text(*name)
			.on_hover_cursor(egui::CursorIcon::PointingHand)
			.clicked()
		{
			v.stops = colors;
		}
	}
	ui.horizontal_wrapped(|ui| {
		ui.label("Свои цвета");
		for (i, stop) in v.stops.iter_mut().enumerate() {
			ui.push_id(i, |ui| {
				ui.color_edit_button_srgb(stop)
					.on_hover_text(format!("Цвет {}", i + 1));
			});
		}
	});
	if let Some(i) = design::segmented(
		ui,
		&["Вправо", "Наискось", "Вниз", "Влево"],
		v.direction as usize,
	) {
		v.direction = i as u8;
	}
	design::slider_row(ui, "Перелив на сообщениях", None, &mut v.tint, 0..=100, "%");
	design::slider_row(ui, "Свечение кромки", None, &mut v.edge, 0..=100, "%");
	design::slider_row(
		ui,
		"Плотность карточек",
		Some("Выше — меньше видно фон"),
		&mut v.density,
		0..=100,
		"%",
	);
	if (6..=15).contains(&s[0]) {
		design::slider_row(
			ui,
			"Движение фона",
			Some("На нуле рисунок неподвижен"),
			&mut v.flow,
			0..=100,
			"%",
		);
	}
	sub(ui, "Узор фона");
	if let Some(i) = design::segmented(
		ui,
		&["Нет", "Точки", "Сетка", "Штрихи", "Круги"],
		v.pattern as usize,
	) {
		v.pattern = i as u8;
	}
	design::switch(
		ui,
		"Мои сообщения справа",
		Some("В широкой ленте личных чатов"),
		&mut v.align_own,
	);
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn local_design_does_not_leak() {
		let mut m = MessagingUi::default();
		m.scene_target = Some((model::Id(1), model::Id(42)));
		m.sync_backdrop();
		let original = scene::state();
		m.personal_toggle(true);
		let (v, c) = recipe(7);
		m.update_backdrop(v, c);
		assert_eq!(scene::state()[0], 7);
		m.scene_target = Some((model::Id(2), model::Id(42)));
		m.sync_backdrop();
		assert_eq!(scene::state(), original);
		m.scene_target = Some((model::Id(1), model::Id(42)));
		m.sync_backdrop();
		assert_eq!(scene::state(), v);
		m.personal_toggle(false);
		assert_eq!(scene::state(), original);
	}
	#[test]
	fn recipes_are_valid() {
		for n in ORDER {
			let (s, p) = recipe(n);
			scene::sync(Some(s));
			spectrum::sync(p);
			assert_eq!(scene::state(), s);
			assert_eq!(spectrum::get(), p);
			assert_eq!(s[0], n);
		}
	}
}
