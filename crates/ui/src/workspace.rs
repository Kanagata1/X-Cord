use super::{
	MessagingUi,
	design::{self, mix},
	icons::{self, Icon},
};
use egui::{Align2, Color32 as C, FontId, Rect, StrokeKind, Ui, vec2};

// Material, conversation height, radius, icon surface, glyph scale, cover, navigation, tint.
type Style = [u8; 8];
const DEFAULT: Style = [0, 68, 11, 0, 94, 0, 0, 10];
thread_local! {static ACTIVE:std::cell::Cell<Style>=const{std::cell::Cell::new(DEFAULT)};}
pub(super) fn style() -> Style {
	ACTIVE.get()
}
fn validated(mut a: Style) -> Style {
	for (x, (min, max)) in a.iter_mut().zip([
		(0, 7),
		(50, 76),
		(0, 22),
		(0, 2),
		(75, 125),
		(0, 1),
		(0, 3),
		(0, 35),
	]) {
		*x = (*x).clamp(min, max);
	}
	a
}
const THEMES: [(&str, &str, [u8; 3], Style); 8] = [
	("Север", "Спокойный", [91, 102, 220], DEFAULT),
	(
		"Бумага",
		"Тёплый",
		[181, 87, 51],
		[1, 62, 7, 0, 96, 0, 1, 7],
	),
	(
		"Контраст",
		"Чёткие линии",
		[32, 144, 122],
		[2, 60, 4, 2, 100, 0, 0, 0],
	),
	(
		"Ирис",
		"Цветные панели",
		[153, 81, 213],
		[3, 72, 18, 1, 96, 1, 1, 26],
	),
	(
		"Liquid Glass",
		"Прозрачный",
		[108, 92, 231],
		[0, 68, 16, 1, 96, 1, 0, 10],
	),
	(
		"Индиго",
		"Контраст · чаты справа",
		[67, 147, 244],
		[5, 72, 20, 1, 105, 1, 2, 14],
	),
	(
		"Фолио",
		"Чтение · X открывает чаты",
		[212, 115, 68],
		[6, 64, 3, 0, 96, 0, 1, 5],
	),
	(
		"Пульс",
		"Линия времени · компактный",
		[21, 177, 142],
		[7, 50, 5, 2, 92, 0, 0, 8],
	),
];
fn rgb(n: u32) -> C {
	let [_, r, g, b] = n.to_be_bytes();
	C::from_rgb(r, g, b)
}
fn tones(material: u8, dark: bool) -> [u32; 6] {
	match (material, dark) {
		(5, true) => [0x070d21, 0x101833, 0x0a1026, 0x1b2b50, 0xf6faff, 0xb5c9e8],
		(6, true) => [0x171413, 0x24211e, 0x201c1a, 0x36302a, 0xfff3dd, 0xd7bfa7],
		(6, false) => [0xece6d8, 0xfaf4e5, 0xfff9ec, 0xf1e9d7, 0x30291f, 0x695e52],
		(7, true) => [0x081214, 0x0d1b1e, 0x0b161a, 0x173034, 0xeafffb, 0xabc8c7],
		(1, true) => [0x181614, 0x211e1a, 0x27241f, 0x36312b, 0xfff3e5, 0xcac0b2],
		(1, false) => [0xece7de, 0xf5f0e7, 0xfffbf3, 0xf0e9dd, 0x30291f, 0x695e52],
		(2, true) => [0x000000, 0x0b0c0d, 0x000000, 0x1e2022, 0xffffff, 0xd3d9df],
		(2, false) => [0xe0e4e6, 0xf6f7f9, 0xffffff, 0xe8ecef, 0x050607, 0x303940],
		(3, true) => [0x130f20, 0x1d192b, 0x1a1725, 0x322c40, 0xfff9ff, 0xcac1d7],
		(3, false) => [0xe9e5f6, 0xf4f0ff, 0xfefbff, 0xeeeaf6, 0x251838, 0x655375],
		(_, true) => [0x101115, 0x17181e, 0x1d1e25, 0x292b34, 0xf5f5fa, 0xb0b3c2],
		_ => [0xe8ebef, 0xf3f5f8, 0xffffff, 0xeff1f6, 0x171925, 0x565d70],
	}
}
pub(super) fn tune(p: &mut design::Palette, dark: bool) {
	let a = style();
	let [base, side, chat, raised, text, muted] = tones(a[0], dark);
	let tint = f32::from(a[7]) / 100.;
	p.base = mix(rgb(base), p.accent, tint * 0.25);
	p.canvas = p.base;
	p.sidebar = mix(rgb(side), p.accent, tint * 0.48);
	p.chat = mix(rgb(chat), p.accent, tint * 0.15);
	p.surface = mix(p.chat, rgb(raised), 0.73);
	p.raised = mix(rgb(raised), p.accent, tint * 0.25);
	p.text_strong = rgb(text);
	p.text = mix(rgb(text), p.chat, 0.06);
	p.muted = rgb(muted);
	p.hover = mix(p.sidebar, p.text_strong, 0.07);
	p.selected = mix(p.sidebar, p.accent, if dark { 0.29 } else { 0.16 });
	p.border = mix(
		p.sidebar,
		p.text_strong,
		if a[0] == 2 { 0.38 } else { 0.12 },
	);
}
// The studio is also shown in the narrow modal and inside the full settings page.
const TABS: [(usize, &str, Icon); 5] = [
	(4, "Сцена", Icon::Image),
	(0, "Темы", Icon::Palette),
	(1, "Чат", Icon::Bubble),
	(2, "Кнопки", Icon::Apps),
	(3, "Эффекты", Icon::Sparkle),
];

fn hover(ui: &Ui, hit: &egui::Response) -> f32 {
	ui.ctx().animate_bool_with_time(
		hit.id.with("studio-hover"),
		hit.hovered() || hit.has_focus(),
		crate::motion::time(ui.ctx(), 0.14),
	)
}

// A live diagram of the preset's panel placement, density and call artwork.
fn thumbnail(ui: &Ui, bounds: Rect, index: usize, accent: C, hot: f32) {
	let shape = THEMES[index].3;
	let light = !ui.visuals().dark_mode;
	let [base, side, chat, _, ink, _] = tones(shape[0], !light);
	let bg = rgb(base);
	let fg = rgb(ink);
	let paint = ui
		.painter()
		.with_clip_rect(bounds.intersect(ui.clip_rect()));
	paint.rect_filled(bounds, 9, bg);
	let mut body = bounds.shrink(4.);
	let tint = mix(rgb(side), accent, if index == 4 { 0.52 } else { 0.20 });
	if shape[6] == 0 {
		let dock = body.with_max_x(body.left() + 10.);
		paint.rect_filled(dock, 3, tint);
		for i in 0..4 {
			paint.circle_filled(
				dock.center_top() + vec2(0., 6. + i as f32 * 10.),
				2.3,
				if i == 0 { accent } else { mix(tint, fg, 0.44) },
			);
		}
		body.min.x += 13.;
	} else {
		let dock = body.with_max_y(body.top() + 7.);
		paint.rect_filled(dock, 3, tint);
		paint.rect_filled(
			Rect::from_center_size(dock.center(), vec2(body.width() * 0.22, 4.)),
			2,
			accent,
		);
		body.min.y += 10.;
	}
	let curves = (shape[2] / 4).min(4);
	if index != 6 {
		let width = (body.width() * 0.28).min(58.);
		let list = if shape[6] == 2 {
			let list = body.with_min_x(body.right() - width);
			body.max.x -= width + 3.;
			list
		} else {
			let list = body.with_max_x(body.left() + width);
			body.min.x += width + 3.;
			list
		};
		paint.rect_filled(list, curves, tint);
		let pitch = list.height() / 4.;
		for j in 0..4 {
			let row = Rect::from_min_size(
				list.min + vec2(2., j as f32 * pitch + 1.),
				vec2(width - 4., pitch - 2.),
			);
			if j == 1 {
				paint.rect_filled(row, curves, mix(tint, accent, 0.75));
			}
			paint.circle_filled(row.left_center() + vec2(4., 0.), 2.2, mix(accent, fg, 0.65));
			paint.hline(
				row.left() + 9.0..=row.right() - 2.,
				row.center().y,
				(1.6, mix(tint, fg, 0.48)),
			);
		}
	} else {
		body = body.shrink2(vec2(body.width() * 0.13, 0.));
	}
	paint.rect_filled(
		body,
		curves,
		if index == 4 {
			mix(tint, rgb(chat), 0.38)
		} else {
			rgb(chat)
		},
	);
	if shape[5] != 0 {
		let top = body.with_max_y(body.top() + body.height() * 0.44);
		paint.rect_filled(top, curves, mix(bg, accent, 0.57));
		let c = top.right_center() - vec2(top.width() * (0.23 + hot * 0.07), 0.);
		match index {
			5 => {
				paint.circle_filled(c, top.height() * 0.33, rgb(0x9acaef));
				paint.line_segment(
					[c - vec2(12., -3.), c + vec2(12., -3.)],
					(1.4, rgb(0xffcb97)),
				);
			}
			3 => {
				paint.circle_filled(c, top.height() * 0.34, rgb(0xffd5bc));
				for (offset, h) in [(0.23, 0.72), (0.54, 0.5), (0.75, 0.35)] {
					let x = top.left() + offset * top.width();
					let half = top.width() * 0.22;
					paint.add(egui::Shape::convex_polygon(
						vec![
							egui::pos2(x - half, top.bottom()),
							egui::pos2(x, top.bottom() - top.height() * h),
							egui::pos2(x + half, top.bottom()),
						],
						mix(bg, accent, h * 0.55),
						egui::Stroke::NONE,
					));
				}
			}
			_ => {
				for j in 0..3 {
					let end = top.right() - 2. - j as f32 * 7.;
					paint.line_segment(
						[
							egui::pos2(end - 20., top.bottom() - 1.),
							egui::pos2(end, top.top() + 1.),
						],
						(3., C::from_white_alpha(60)),
					);
				}
			}
		}
		body.min.y = top.bottom() + 1.;
	}
	let count = match index {
		7 => 5,
		3..=5 => 2,
		_ => 3,
	};
	let pitch = body.height() / count as f32;
	if index == 7 {
		paint.vline(body.left() + 4., body.y_range(), (1., accent));
	}
	for i in 0..count {
		let row = Rect::from_min_size(
			body.min + vec2(2., pitch * i as f32 + 1.),
			vec2(body.width() - 4., pitch - 2.),
		);
		if index == 1 || index == 6 {
			paint.hline(row.x_range(), row.bottom(), (1., mix(rgb(chat), fg, 0.17)));
		}
		if (3..=5).contains(&index) {
			paint.rect_filled(
				row,
				curves,
				mix(rgb(chat), accent, if i == 1 { 0.56 } else { 0.24 }),
			);
		}
		let color = if i == 1 {
			accent
		} else {
			mix(fg, accent, 0.32)
		};
		paint.circle_filled(
			row.left_center() + vec2(3., 0.),
			(pitch * 0.24).min(3.),
			color,
		);
		let length = if i == 1 { 0.68 } else { 0.46 };
		paint.hline(
			row.left() + 9.0..=row.left() + row.width() * (length + hot * 0.08),
			row.center().y,
			(2., mix(fg, rgb(chat), 0.4)),
		);
	}
}

fn presets(ui: &mut Ui, active: usize) -> Option<usize> {
	let p = design::palette(ui);
	let width = ui.available_width();
	let cols = if width >= 576. {
		4
	} else if width >= 258. {
		2
	} else {
		1
	};
	let gap = 8.;
	let size = vec2((width - gap * (cols - 1) as f32) / cols as f32, 92.);
	let rows = THEMES.len().div_ceil(cols);
	let (area, grid) = ui.allocate_exact_size(
		vec2(width, rows as f32 * (size.y + gap) - gap),
		egui::Sense::hover(),
	);
	let mut picked = None;
	for (i, (title, subtitle, c, _)) in THEMES.iter().enumerate() {
		let pos = area.min
			+ vec2(
				(i % cols) as f32 * (size.x + gap),
				(i / cols) as f32 * (size.y + gap),
			);
		let r = Rect::from_min_size(pos, size);
		let hit = ui.interact(r, grid.id.with(i), egui::Sense::click());
		let chosen = active == i;
		let tone = C::from_rgb(c[0], c[1], c[2]);
		hit.widget_info(|| {
			egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), chosen, *title)
		});
		if hit.clicked() {
			picked = Some(i);
		}
		if !ui.is_rect_visible(r) {
			continue;
		}
		let hot = hover(ui, &hit);
		let fill = mix(p.surface, tone, if chosen { 0.24 } else { 0.12 * hot });
		let edge = if hit.has_focus() {
			p.text_strong
		} else if chosen {
			mix(tone, p.text_strong, 0.25)
		} else {
			mix(p.border, tone, hot)
		};
		let drawer = ui.painter();
		drawer.rect_filled(r, 13, fill);
		drawer.rect_stroke(
			r,
			13,
			(if chosen { 1.8 } else { 1. }, edge),
			StrokeKind::Inside,
		);
		let mock = r.shrink(5.).with_max_y(r.top() + 60.);
		thumbnail(ui, mock, i, tone, hot);
		drawer.text(
			r.left_bottom() + vec2(11., -16.),
			Align2::LEFT_CENTER,
			*title,
			FontId::new(13.5, design::semibold_family(ui.ctx())),
			p.text_strong,
		);
		let at = r.right_bottom() - vec2(16., 16.);
		drawer.circle_filled(at, if chosen { 8. } else { 4. + hot }, tone);
		if chosen {
			icons::paint(
				drawer,
				Icon::Check,
				Rect::from_center_size(at, vec2(12., 12.)),
				C::WHITE,
			);
		}
		hit.on_hover_cursor(egui::CursorIcon::PointingHand)
			.on_hover_text(*subtitle);
	}
	picked
}

const ACCENTS: [(&str, u32); 30] = [
	("Лаванда", 0xb499fb),
	("Сирень", 0xa360dc),
	("Орхидея", 0xd955c5),
	("Пион", 0xf364a3),
	("Коралл", 0xfa6175),
	("Мандарин", 0xff943b),
	("Мёд", 0xffc248),
	("Лайм", 0xb9db50),
	("Мята", 0x51d6a8),
	("Лёд", 0x7bdbf6),
	("Индиго", 0x7261de),
	("Аметист", 0x9851d5),
	("Фуксия", 0xcf4cb8),
	("Малина", 0xdd4f88),
	("Мак", 0xde4a4b),
	("Апельсин", 0xe37136),
	("Охра", 0xd89821),
	("Олива", 0xaaa019),
	("Лист", 0x539537),
	("Изумруд", 0x20a363),
	("Бирюза", 0x189580),
	("Лазурь", 0x168faa),
	("Сапфир", 0x327dcc),
	("Василёк", 0x5267db),
	("Слива", 0x766391),
	("Кедр", 0x99624a),
	("Сталь", 0x697386),
	("Графит", 0x393e47),
	("Серебро", 0xc0c6d6),
	("Жемчуг", 0xffeddb),
];
fn swatches(ui: &mut Ui, accent: &mut Option<[u8; 3]>) {
	let p = design::palette(ui);
	let w = ui.available_width();
	let columns = if w >= 295. { 10 } else { 6 };
	let pitch = w / columns as f32;
	let (area, base) = ui.allocate_exact_size(
		vec2(w, ACCENTS.len().div_ceil(columns) as f32 * 32.),
		egui::Sense::hover(),
	);
	for (i, (name, n)) in ACCENTS.iter().enumerate() {
		let c = rgb(*n);
		let [red, green, blue, _] = c.to_srgba_unmultiplied();
		let value = [red, green, blue];
		let selected = *accent == Some(value);
		let row = area.min + vec2((i % columns) as f32 * pitch, (i / columns) as f32 * 32.);
		let r = Rect::from_min_size(row, vec2(pitch, 32.));
		let hit = ui.interact(r, base.id.with(i), egui::Sense::click());
		let hot = hover(ui, &hit);
		hit.widget_info(|| {
			egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), selected, *name)
		});
		ui.painter().circle_filled(r.center(), 11. + hot, c);
		if selected || hit.has_focus() || hit.hovered() {
			ui.painter()
				.circle_stroke(r.center(), 13.8, (1.5, p.text_strong));
		}
		if selected {
			let ink = if c.r() as u16 * 3 + c.g() as u16 * 6 + c.b() as u16 > 1450 {
				C::BLACK
			} else {
				C::WHITE
			};
			icons::paint(
				ui.painter(),
				Icon::Check,
				Rect::from_center_size(r.center(), vec2(15., 15.)),
				ink,
			);
		}
		if hit.clicked() {
			*accent = Some(value)
		}
		hit.on_hover_cursor(egui::CursorIcon::PointingHand)
			.on_hover_text(*name);
	}
}
impl MessagingUi {
	pub fn sync_workspace_style(&self) {
		crate::deck::sync(self.deck);
		crate::kinetic::sync(self.kinetic);
		self.sync_backdrop();
		let initial = THEMES[3].3;
		ACTIVE.set(validated(self.workspace_style.unwrap_or(initial)));
	}
	pub fn choose_workspace(&mut self, n: usize, ctx: &egui::Context) {
		let Some(&(_, _, tone, shape)) = THEMES.get(n) else {
			return;
		};
		self.focus_chat = n == 6;

		self.workspace_style = Some(shape);
		self.primary_color = Some(tone);
		self.glass_disabled &= !(design::GLASS_OFF | design::LEGACY_GLASS);
		if n == 4 {
			self.glass_disabled |= design::LEGACY_GLASS;
		}
		self.nova_chat = Some(match n {
			5 => [0, 20, 9, 92, 22, 0, 1, 1, 0, 1],
			6 => [2, 1, 11, 72, 0, 0, 0, 0, 0, 1],
			7 => [1, 2, 2, 100, 6, 1, 0, 0, 0, 1],
			1 => [2, 4, 6, 90, 4, 0, 0, 0, 0, 1],
			2 => [1, 2, 3, 100, 0, 1, 3, 0, 0, 1],
			3 => [0, 18, 7, 96, 18, 1, 0, 0, 0, 1],
			4 => [1, 14, 5, 96, 9, 1, 2, 0, 0, 1],
			_ => [1, 10, 4, 97, 0, 0, 0, 0, 0, 1],
		});
		self.sync_workspace_style();
		design::set_primary_color(self.primary_color);
		design::set_glass_disabled(self.glass_disabled);
		if design::variant() != design::Variant::Standard {
			design::set_variant(design::Variant::Standard);
			self.theme_variant_changed = Some(design::Variant::Standard);
		}
		design::apply(ctx);
		ctx.request_repaint();
	}
	pub(super) fn studio_panel(&mut self, ui: &mut Ui) {
		let p = design::palette(ui);
		egui::Panel::right("workspace-style")
			.exact_size(380.)
			.show_separator_line(false)
			.frame(egui::Frame::new().fill(p.sidebar).inner_margin(16))
			.show(ui, |ui| {
				ui.horizontal(|ui| {
					let (mark, _) = ui.allocate_exact_size(vec2(32., 32.), egui::Sense::hover());
					ui.painter().rect_filled(mark, 10, p.selected);
					icons::paint(ui.painter(), Icon::Sliders, mark.shrink(6.), p.text_strong);
					ui.label(design::semibold(ui, "Студия", 21.));
					ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
						if icons::button(ui, Icon::Close, 32., "Закрыть").clicked() {
							self.studio_open = false;
						}
					});
				});
				ui.add_space(8.);
				self.style_tabs(ui);
				ui.add_space(10.);
				egui::ScrollArea::vertical()
					.id_salt(("side-style", self.studio_tab))
					.auto_shrink([false, false])
					.show(ui, |ui| {
						ui.set_width(ui.available_width());
						self.style_body(ui);
					});
			});
	}
	fn style_tabs(&mut self, ui: &mut Ui) {
		let p = design::palette(ui);
		let width = ui.available_width();
		self.collection_tabs(ui);
		if self.studio_tab == 5 || self.studio_tab == 6 {
			return;
		}
		let (rack, strip) = ui.allocate_exact_size(vec2(width, 60.), egui::Sense::hover());
		ui.painter().rect_filled(rack, 15, p.base);
		let slot = (width - 8.) / TABS.len() as f32;
		for (column, (tab, label, icon)) in TABS.into_iter().enumerate() {
			let r = Rect::from_min_size(
				rack.min + vec2(4. + column as f32 * slot, 4.),
				vec2(slot, 52.),
			);
			let hit = ui.interact(r, strip.id.with(tab), egui::Sense::click());
			let selected = self.studio_tab == tab;
			let hot = hover(ui, &hit);
			let on = ui.ctx().animate_bool_with_time(
				hit.id.with("active"),
				selected,
				crate::motion::time(ui.ctx(), 0.18),
			);
			let back = mix(mix(p.base, p.hover, hot), p.selected, on);
			let ink = mix(p.muted, p.text_strong, hot.max(on));
			ui.painter().rect_filled(r.shrink(1.), 11, back);
			if selected || hit.has_focus() {
				ui.painter().rect_stroke(
					r.shrink(1.),
					11,
					(
						1.,
						if hit.has_focus() {
							p.text_strong
						} else {
							mix(back, p.accent, 0.64)
						},
					),
					StrokeKind::Inside,
				);
			}
			let center = r.center_top() + vec2(0., 18. - hot);
			icons::paint(
				ui.painter(),
				icon,
				Rect::from_center_size(center, vec2(20., 20.)),
				if selected {
					mix(p.accent, p.text_strong, 0.65)
				} else {
					ink
				},
			);
			let font = FontId::new(
				if slot < 61. { 10.5 } else { 12. },
				design::medium_family(ui.ctx()),
			);
			ui.painter().text(
				r.center_bottom() - vec2(0., 13.),
				Align2::CENTER_CENTER,
				label,
				font,
				ink,
			);
			hit.widget_info(|| {
				egui::WidgetInfo::selected(egui::Role::Tab, ui.is_enabled(), selected, label)
			});
			if hit
				.on_hover_cursor(egui::CursorIcon::PointingHand)
				.clicked()
			{
				self.studio_tab = tab;
			}
		}
		ui.add_space(6.);
	}
	pub(super) fn style_controls(&mut self, ui: &mut Ui) {
		self.style_tabs(ui);
		self.style_body(ui);
	}
	fn style_body(&mut self, ui: &mut Ui) {
		match self.studio_tab {
			6 => {
				self.deck_settings(ui);
				return;
			}
			5 => {
				self.collection(ui);
				return;
			}
			4 => {
				self.scene_options(ui);
				return;
			}
			3 => {
				self.effect_options(ui);
				return;
			}
			1 => {
				self.studio_controls(ui);
				return;
			}
			2 => {
				self.tool_options(ui);
				return;
			}
			_ => {}
		}
		let pref = ui.ctx().options(|o| o.theme_preference);
		let prefs = [
			egui::ThemePreference::Dark,
			egui::ThemePreference::Light,
			egui::ThemePreference::System,
		];
		if let Some(n) = design::segmented(
			ui,
			&["Тёмная", "Светлая", "Система"],
			prefs.iter().position(|v| *v == pref).unwrap_or(2),
		) {
			ui.ctx().set_theme(prefs[n]);
			design::apply(ui.ctx());
		}
		ui.add_space(8.);
		let active = if design::built_in_glass() {
			4
		} else {
			style()[0] as usize
		};
		let keep_id = egui::Id::unique("studio-keep-custom-accent");
		let mut keep = ui.data(|d| d.get_temp::<bool>(keep_id)).unwrap_or(false);
		if let Some(i) = presets(ui, active) {
			let saved = self.primary_color;
			self.choose_workspace(i, ui.ctx());
			if keep && saved.is_some() {
				self.primary_color = saved;
				design::set_primary_color(saved);
				design::apply(ui.ctx());
			}
		}
		ui.add_space(12.);
		ui.label(design::semibold(ui, "Цвет акцента", 16.));
		let mut accent = self.primary_color;
		swatches(ui, &mut accent);
		ui.horizontal_wrapped(|ui| {
			let mut custom = accent.unwrap_or(THEMES[active].2);
			if ui.color_edit_button_srgb(&mut custom).changed() {
				accent = Some(custom);
			}
			ui.label("Свой цвет");
			if ui.button("Цвет темы").clicked() {
				accent = Some(THEMES[active].2);
			}
		});
		design::switch(ui, "Сохранять цвет при смене темы", None, &mut keep);
		ui.data_mut(|d| d.insert_temp(keep_id, keep));
		if accent != self.primary_color {
			self.primary_color = accent;
			design::set_primary_color(accent);
			design::apply(ui.ctx());
		}
		let mut s = style();
		if active != 4 {
			design::slider_row(ui, "Тонировка панелей", None, &mut s[7], 0..=35, "%");
		} else {
			let mut glass = self.glass_style.unwrap_or(design::GLASS_DEFAULT);
			if design::slider_row(ui, "Плотность стекла", None, &mut glass[10], 0..=160, "")
				.changed()
			{
				self.glass_style = Some(glass);
				design::set_glass_style(self.glass_style);
			}
		}
		ui.add_space(12.);
		ui.label(design::semibold(ui, "Навигация", 16.));
		if let Some(n) =
			design::segmented(ui, &["Слева", "Сверху", "Справа", "Снизу"], s[6] as usize)
		{
			s[6] = n as u8;
			let mut opt = self.deck.unwrap_or(crate::deck::defaults());
			opt[0] = 0;
			self.deck = Some(opt);
		}
		design::switch(
			ui,
			"Скрыть список чатов",
			Some("Нажмите X в углу, чтобы вернуть список"),
			&mut self.focus_chat,
		);
		ui.add_space(12.);
		ui.label(design::semibold(ui, "Голосовой звонок", 16.));
		if let Some(n) = design::segmented(
			ui,
			&["В одну строку", "С обложкой"],
			if crate::scene::active() {
				usize::from(crate::scene::banner())
			} else {
				s[5] as usize
			},
		) {
			s[5] = n as u8;
			self.adjust_scene(5, n as u8);
		}
		if s != style() {
			self.workspace_style = Some(s);
			self.sync_workspace_style();
			ui.ctx().request_repaint();
		}
		if !design::matte() && !design::built_in_glass() {
			ui.label(
				"Цветами управляет внешняя тема. Выберите встроенную тему в настройках оформления.",
			);
		}
	}
	fn tool_options(&mut self, ui: &mut Ui) {
		let mut s = style();
		let mut o = self.optics.unwrap_or(design::OPTICS);
		let old = o;
		ui.label(design::semibold(ui, "Набор значков", 16.));
		if let Some(n) = design::segmented(
			ui,
			&["X-Cord", "Bootstrap", "Классика", "Lucide"],
			if crate::fluid::custom_icons() {
				0
			} else {
				o[11].min(2) as usize + 1
			},
		) {
			self.set_custom_icons(n == 0);
			if n != 0 {
				o[11] = (n - 1) as u8;
			}
		}
		ui.horizontal(|ui| {
			for icon in [
				Icon::Phone,
				Icon::Microphone,
				Icon::Video,
				Icon::ScreenShare,
				Icon::Send,
			] {
				let _ = icons::button(ui, icon, 38., "Образец");
			}
		});
		if !crate::fluid::custom_icons() && o[11] == 2 {
			design::slider_row(ui, "Толщина штриха", None, &mut o[12], 0..=248, "");
		}
		design::slider_row(ui, "Размер значков", None, &mut s[4], 75..=125, "%");
		if design::matte() {
			ui.add_space(8.);
			ui.label(design::semibold(ui, "Кнопки", 16.));
			if let Some(n) = design::segmented(ui, &["Чистые", "Заливка", "Контур"], s[3] as usize)
			{
				s[3] = n as u8;
			}
			design::slider_row(ui, "Скругление", None, &mut s[2], 0..=22, " px");
		} else if design::built_in_glass() {
			design::slider_row(ui, "Скругление стекла", None, &mut o[13], 0..=255, "");
		}
		design::slider_row(ui, "Высота чатов", None, &mut s[1], 50..=76, " px");
		design::slider_row(
			ui,
			"Текст в списке",
			None,
			&mut self.text_sizes.channels,
			model::TextSizes::RANGE,
			"%",
		);
		design::switch(
			ui,
			"Плавная прокрутка",
			None,
			&mut self.reading_preferences.smooth_scrolling,
		);
		if ui.button("Вернуть кнопки темы").clicked() {
			o = design::OPTICS;
			self.set_custom_icons(true);
			let theme = if design::built_in_glass() {
				4
			} else {
				s[0] as usize
			};
			s[1..5].copy_from_slice(&THEMES[theme].3[1..5]);
		}
		if s != style() {
			self.workspace_style = Some(s);
			self.sync_workspace_style();
		}
		if o != old {
			self.optics = Some(o);
			design::set_optics(self.optics);
		}
	}
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn workspace_clamps_saved_values() {
		assert_eq!(validated([255; 8]), [7, 76, 22, 2, 125, 1, 3, 35]);
		assert_eq!(validated([0; 8]), [0, 50, 0, 0, 75, 0, 0, 0]);
	}
}
