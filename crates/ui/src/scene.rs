use super::{
	Command, MessagingUi, State,
	design::{self, mix},
	icons::{self, Icon},
	motion,
};
use egui::{Align2, Color32 as C, FontId, Rect, Shape, StrokeKind, Ui, pos2, vec2};
type Scene = [u8; 11];
// Landscape, backdrop light, weather, intensity, speed, call art, bubbles,
// rounding, top navigation, conversation tiles, avatar rings.
const DEFAULT: Scene = [14, 96, 6, 48, 45, 1, 1, 20, 1, 1, 1];
thread_local! {static ACTIVE:std::cell::Cell<Scene>=const{std::cell::Cell::new([0;11])};}
pub(super) fn sync(value: Option<Scene>) {
	let mut v = value.unwrap_or(DEFAULT);
	for (x, max) in v.iter_mut().zip([15, 100, 6, 100, 100, 1, 3, 26, 1, 1, 1]) {
		*x = (*x).min(max);
	}
	ACTIVE.set(v);
}
pub(super) fn state() -> Scene {
	ACTIVE.get()
}
pub(super) fn active() -> bool {
	state()[0] != 0
		&& (design::matte() || design::built_in_glass())
		&& design::variant() == design::Variant::Standard
}
pub(super) fn banner() -> bool {
	active() && state()[5] != 0
}
pub(super) fn tone() -> C {
	match state()[0] {
		2 => C::from_rgb(44, 211, 182),
		3 => C::from_rgb(192, 147, 251),
		4 => C::from_rgb(255, 90, 146),
		5 => C::from_rgb(38, 207, 204),
		6..=15 => crate::spectrum::colors()[0],
		_ => C::from_rgb(255, 123, 128),
	}
}
fn ink() -> C {
	match state()[0] {
		2 => C::from_rgb(9, 24, 39),
		3 => C::from_rgb(29, 20, 47),
		4 => C::from_rgb(10, 17, 45),
		5 => C::from_rgb(17, 44, 55),
		6..=15 => C::from_rgb(16, 12, 35),
		_ => C::from_rgb(22, 18, 44),
	}
}
fn texture(ui: &Ui, n: u8) -> egui::TextureHandle {
	let key = egui::Id::unique("scene-art").with(n);
	if let Some(t) = ui.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
		return t;
	}
	let bytes: &[u8] = match n {
		14 => include_bytes!("../../../assets/xcord/optic.png"),
		15 => include_bytes!("../../../assets/xcord/ember.png"),
		_ => include_bytes!("../../../assets/xcord/prism.png"),
	};
	let image = image::load_from_memory(bytes)
		.expect("bundled scene")
		.into_rgba8();
	let t = ui.ctx().load_texture(
		format!("scene-{n}"),
		egui::ColorImage::from_rgba_unmultiplied(
			[image.width() as usize, image.height() as usize],
			&image,
		),
		egui::TextureOptions::LINEAR,
	);
	ui.data_mut(|d| d.insert_temp(key, t.clone()));
	t
}
pub(super) fn panorama(ui: &Ui, r: Rect, n: u8, radius: u8, alpha: f32, focus: f32) {
	if !r.is_positive() || !ui.is_rect_visible(r) {
		return;
	}
	if (1..=5).contains(&n) {
		crate::graphic::paint(ui, r, n, radius, alpha);
		return;
	}
	if (10..=13).contains(&n) {
		crate::horizons::paint(ui, r, n, alpha, 2);
		return;
	}
	if (7..=9).contains(&n) {
		crate::spectrum::poster(ui, r, n, radius, alpha);
		return;
	}
	let tex = texture(ui, n);
	let uv = crate::avatars::cover_uv(tex.resolution_vec2(), r.size());
	let start = (egui::Vec2::splat(1.) - uv.size()) * vec2(focus, 0.51);
	let rect = egui::epaint::RectShape::filled(r, radius, C::WHITE.gamma_multiply(alpha))
		.with_texture(tex.id(), Rect::from_min_size(start.to_pos2(), uv.size()));
	ui.painter().add(rect);
}
fn wash(ui: &Ui, r: Rect, a: C, b: C, vertical: bool) {
	let mut mesh = egui::Mesh::default();
	for (pos, c) in [
		(r.left_top(), a),
		(r.right_top(), if vertical { a } else { b }),
		(r.right_bottom(), b),
		(r.left_bottom(), if vertical { b } else { a }),
	] {
		mesh.colored_vertex(pos, c);
	}
	mesh.add_triangle(0, 1, 2);
	mesh.add_triangle(0, 2, 3);
	ui.painter().add(Shape::mesh(mesh));
}
pub(super) fn particles(ui: &Ui, r: Rect) {
	weather(ui, r, state(), 0.47);
}
fn weather(ui: &Ui, r: Rect, s: Scene, opacity: f32) {
	if s[2] == 0 || s[3] == 0 || !r.is_positive() || !ui.is_rect_visible(r) {
		return;
	}
	if matches!(s[2], 2 | 5 | 6) {
		if opacity < 0.8 {
			let kind = match s[2] {
				2 => 1,
				5 => 2,
				_ => 3,
			};
			crate::ambience::paint(ui, r, kind, s[3], s[4]);
		}
		return;
	}
	let moving = s[4] > 0 && !motion::reduced(ui.ctx()) && motion::visible_window(ui.ctx());
	let time = if moving {
		ui.input(|i| i.time as f32) * (0.12 + s[4] as f32 * 0.017)
	} else {
		0.
	};
	let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
	let count = (s[3] as f32 * (r.area() / 410000.).clamp(0.35, 1.5)) as usize;
	for i in 0..count {
		let seed = i as f32 * 2.39996;
		let depth = 0.5 + 0.5 * seed.cos().abs();
		let phase = time * depth;
		let y = (i as f32 * 0.618
			+ phase
				* match s[2] {
					1 => -0.085,
					3 => 0.62,
					4 => -0.025,
					_ => 0.13,
				})
		.rem_euclid(1.);
		let x = (i as f32 * 0.3717 + 0.05 * (seed + phase).sin()
			- if s[2] == 3 { phase * 0.053 } else { 0. })
		.rem_euclid(1.);
		let c = r.min + r.size() * vec2(x, y);
		let a = opacity
			* (0.62 + 0.36 * (seed + phase * 1.6).cos())
			* (y * 9.).min(1.).min((1. - y) * 9.);
		match s[2] {
			1 => {
				let col = C::from_rgb(255, 211, 142);
				p.circle_filled(c, 5. * depth, col.gamma_multiply(a * 0.14));
				p.circle_filled(c, 2. * depth, col.gamma_multiply(a));
			}
			3 => {
				p.line_segment(
					[c, c + vec2(-2., 12.) * depth],
					(1., C::from_rgb(172, 216, 255).gamma_multiply(a)),
				);
			}
			_ => {
				let h = vec2(4., 0.) * depth;
				let v = vec2(0., 6.) * depth;
				for (a1, b1) in [(h, v), (v, -h), (-h, -v), (-v, h)] {
					p.add(Shape::convex_polygon(
						vec![c, c + a1, c + (a1 + b1) * 0.25],
						C::WHITE.gamma_multiply(a),
						egui::Stroke::NONE,
					));
					p.add(Shape::convex_polygon(
						vec![c, c + (a1 + b1) * 0.25, c + b1],
						C::WHITE.gamma_multiply(a),
						egui::Stroke::NONE,
					));
				}
			}
		}
	}
	if moving {
		motion::background_frame(ui.ctx(), 32);
	}
}
thread_local! {static HEADER:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn has_cover() -> bool {
	HEADER.get()
}
pub(super) fn begin() {
	HEADER.set(false);
}
fn split_at(n: u8) -> f32 {
	match n {
		1 => 0.69,
		2 => 0.74,
		4 => 0.72,
		5 => 0.76,
		6 => 0.65,
		14 | 15 => 0.68,
		_ => 0.71,
	}
}
pub(super) fn cover(ui: &Ui, r: Rect) {
	HEADER.set(true);
	let s = state();
	if !r.is_positive() {
		return;
	}
	if (1..=5).contains(&s[0]) {
		crate::graphic::paint(ui, r, s[0], s[7], 1.);
		if s[0] == 5 {
			ui.painter().rect_filled(r, s[7], C::from_black_alpha(88));
		}
	} else if (10..=13).contains(&s[0]) {
		crate::horizons::paint(ui, r, s[0], 1., 1);
	} else if (7..=9).contains(&s[0]) {
		crate::spectrum::art(ui, r, s[0], true, 1.);
	} else {
		let tex = texture(ui, s[0]);
		let h = split_at(s[0]);
		let aspect = tex.resolution_vec2().x / tex.resolution_vec2().y;
		let size = crate::avatars::cover_uv(vec2(aspect, h), r.size()).size() * vec2(1., h);
		let uv = Rect::from_min_size(pos2((1. - size.x) * 0.69, h - size.y), size);
		ui.painter()
			.add(egui::epaint::RectShape::filled(r, s[7], C::WHITE).with_texture(tex.id(), uv));
	}
	ui.painter().rect_filled(r, s[7], C::from_black_alpha(20));
	let pane = r.shrink(1.);
	wash(
		ui,
		pane.with_max_x(r.left() + r.width() * 0.60),
		ink().gamma_multiply(0.78),
		C::TRANSPARENT,
		false,
	);
	wash(
		ui,
		pane.with_max_y((r.top() + 46.).min(r.bottom())),
		C::from_black_alpha(206),
		C::from_black_alpha(127),
		true,
	);
	wash(
		ui,
		pane.with_min_y((r.top() + 46.).min(r.bottom()))
			.with_max_y((r.top() + 82.).min(r.bottom())),
		C::from_black_alpha(127),
		C::TRANSPARENT,
		true,
	);
	weather(ui, r.shrink(14.), s, 0.86);
	ui.painter()
		.rect_stroke(r, s[7], (1., C::from_white_alpha(48)), StrokeKind::Inside);
}
// Pan within the original texture; the message layout and scroll offsets never move.
fn drifting_uv(ui: &Ui, uv: Rect) -> Rect {
	let phase = crate::spectrum::phase(ui);
	if phase == 0. {
		return uv;
	}
	let inset = uv.size() * 0.06;
	let offset = vec2((phase * 0.49).sin(), (phase * 0.37).cos()) * 0.5 + vec2(0.5, 0.5);
	Rect::from_min_size(uv.min + inset * offset, uv.size() - inset)
}
pub(super) fn wall(ui: &Ui, r: Rect) {
	let s = state();
	let dark = ui.visuals().dark_mode;
	let bg = if dark {
		ink()
	} else {
		design::palette(ui).chat
	};
	ui.painter().rect_filled(r, 0, bg);
	// Keep the art brightest at the edge, off the text column. The separate
	// particle pass stays crisp even at the lowest wallpaper brightness.
	let opacity = s[1] as f32 * if dark { 0.0082 } else { 0.0045 };
	if (1..=5).contains(&s[0]) {
		crate::graphic::paint(
			ui,
			r,
			s[0],
			0,
			if dark && s[0] == 5 {
				opacity * 0.49
			} else {
				opacity
			},
		);
	} else if (10..=13).contains(&s[0]) {
		crate::horizons::paint(ui, r, s[0], opacity, if HEADER.get() { 3 } else { 0 });
	} else if (7..=9).contains(&s[0]) {
		crate::spectrum::art(ui, r, s[0], false, opacity);
	} else if HEADER.get() && r.is_positive() {
		let tex = texture(ui, s[0]);
		let start = split_at(s[0]);
		let visible = (1.26 * r.width() / r.height() * (1. - start)
			/ (tex.resolution_vec2().x / tex.resolution_vec2().y))
			.min(1.);
		let uv = Rect::from_min_size(
			pos2((1. - visible) * 0.68, start),
			vec2(visible, 1. - start),
		);
		ui.painter().image(
			tex.id(),
			r,
			drifting_uv(ui, uv),
			C::WHITE.gamma_multiply(opacity),
		);
	} else if r.is_positive() {
		let tex = texture(ui, s[0]);
		let size = crate::avatars::cover_uv(tex.resolution_vec2(), r.size()).size();
		let start = (egui::Vec2::splat(1.) - size) * vec2(0.68, 0.51);
		let uv = Rect::from_min_size(start.to_pos2(), size);
		ui.painter().image(
			tex.id(),
			r,
			drifting_uv(ui, uv),
			C::WHITE.gamma_multiply(opacity),
		);
	}
	wash(
		ui,
		r,
		bg.gamma_multiply(0.17),
		bg.gamma_multiply(0.56),
		true,
	);
	if !crate::deck::stagger(crate::spectrum::get().align_own) {
		wash(
			ui,
			r,
			bg.gamma_multiply(0.43),
			bg.gamma_multiply(0.035),
			false,
		);
	}
	crate::spectrum::pattern(ui, r);
	weather(ui, r, s, 0.47);
}
// Match short cards to the actual painted text and embeds, without changing
// the measured row, wrapping, hit testing or scroll anchors.
pub(super) fn card_rect(ui: &Ui, r: Rect, start: usize) -> Rect {
	if crate::deck::mode() == 4
		|| (state()[6] != 1 && crate::deck::mode() != 2)
		|| !ui.is_rect_visible(r)
	{
		return r;
	}
	let end = ui.ctx().graphics(|g| {
		g.get(ui.layer_id())
			.into_iter()
			.flat_map(|list| list.all_entries().skip(start + 1))
			.map(|entry| {
				entry
					.shape
					.visual_bounding_rect()
					.intersect(entry.clip_rect)
					.right()
			})
			.fold(r.left() + 160., f32::max)
	});
	r.with_max_x((end + 24.).min(r.right()))
}
pub(super) fn bubble(ui: &Ui, r: Rect, own: bool, chat: [u8; 10]) -> Shape {
	let s = state();
	let p = design::palette(ui);
	let dark = ui.visuals().dark_mode;
	let r = r.shrink2(vec2(7., 2.));
	let base = if dark {
		mix(ink(), p.raised, 0.30)
	} else {
		C::WHITE
	};
	let hue = if own {
		mix(p.accent, tone(), 0.38)
	} else {
		p.accent
	};
	let tint = if own {
		0.19 + chat[4] as f32 * 0.004
	} else {
		0.025
	};
	let fill = mix(base, hue, tint * if dark { 1. } else { 0.55 });
	let radius = if s[6] == 2 && crate::deck::message_style() == 0 {
		3
	} else {
		s[7]
	};
	let v = crate::spectrum::get();
	let colors = crate::spectrum::colors();
	let glass = design::built_in_glass();
	let tint = v.tint as f32 * if dark { 0.0042 } else { 0.003 };
	let density = 0.56 + 0.0044 * v.density as f32;
	let material = if glass {
		0.68 + 0.002 * design::glass_density() as f32
	} else {
		1.
	};
	let opacity = (density * material * if s[6] == 3 { 0.74 } else { 1. })
		.clamp(if dark { 0.47 } else { 0.7 }, 1.);
	if let Some(new) = crate::deck::bubble(ui, r, own, fill, opacity, radius, chat) {
		return new;
	}
	let mut layers = Vec::with_capacity(3);
	if own || glass {
		layers.push(crate::spectrum::lacquer(
			r,
			radius as f32,
			colors.map(|c| mix(fill, c, if own { tint } else { tint * 0.12 })),
			opacity,
			if glass { 0.16 } else { 0.035 },
		));
	} else {
		layers.push(Shape::rect_filled(r, radius, fill.gamma_multiply(opacity)));
	}
	if v.edge > 0 {
		layers.push(crate::spectrum::rim(
			r,
			radius as f32,
			if chat[7] > 0 { 1.4 } else { 0.9 },
			colors,
			v.edge as f32 * if own { 0.009 } else { 0.003 },
		));
	}
	if s[6] == 2 || own && chat[5] > 0 {
		layers.push(Shape::rect_filled(
			Rect::from_center_size(
				r.left_center() + vec2(2., 0.),
				vec2(3., (r.height() - 8.).max(1.)),
			),
			2,
			hue,
		));
	}
	Shape::Vec(layers)
}
pub(super) fn conversation(ui: &Ui, r: Rect, hit: &egui::Response, on: bool, hot: bool) {
	let s = state();
	let p = design::palette(ui);
	let k = ui.ctx().animate_bool_with_time(
		hit.id.with("art-hover"),
		hot,
		motion::time(ui.ctx(), 0.16),
	);
	let radius = s[7].min(15);
	let color = mix(p.accent, tone(), 0.28);
	let dark = ui.visuals().dark_mode;
	// One highlighted row anchors the list. Keep the unselected rows on the
	// surface itself so individual avatars and unread marks remain legible.
	let face = r.shrink2(vec2(1., 0.));
	if on {
		let bg = mix(p.sidebar, color, if dark { 0.35 } else { 0.16 });
		let colors = crate::spectrum::colors();
		if design::built_in_glass() && crate::fluid::enabled() {
			crate::fluid::surface(ui, hit, face, radius as f32, bg, color, true);
		} else {
			ui.painter().add(crate::spectrum::lacquer(
				face,
				radius as f32,
				colors.map(|c| mix(bg, c, if dark { 0.09 } else { 0.045 })),
				1.,
				0.035,
			));
		}
		let line = mix(color, p.text_strong, if dark { 0.52 } else { 0.24 });
		ui.painter().rect_filled(
			Rect::from_center_size(
				face.left_center() + vec2(2., 0.),
				vec2(3., face.height() * 0.43),
			),
			2,
			line,
		);
	} else if k > 0. {
		ui.painter()
			.rect_filled(face, radius, p.hover.gamma_multiply(k));
	}
	if hit.has_focus() {
		ui.painter()
			.rect_stroke(face, radius, (1.5, p.text_strong), StrokeKind::Inside);
	}
}

impl MessagingUi {
	pub(super) fn adjust_scene(&mut self, index: usize, value: u8) {
		if active() {
			let mut s = state();
			s[index] = value;
			self.update_backdrop(s, crate::spectrum::get());
		}
	}
	pub fn sync_motion(&self, ctx: &egui::Context, system_reduced: bool) {
		ctx.data_mut(|d| d.insert_temp(egui::Id::unique("xcord-system-reduced"), system_reduced));
		motion::set_reduced(
			ctx,
			match self.reduce_motion {
				model::ReduceMotion::System => system_reduced,
				model::ReduceMotion::Off => false,
				model::ReduceMotion::On => true,
			},
		);
	}

	pub(super) fn motion_options(&mut self, ui: &mut Ui) {
		use model::ReduceMotion;
		ui.label(design::semibold(ui, "Анимации X-Cord", 16.));
		let selected = match self.reduce_motion {
			ReduceMotion::System => 0,
			ReduceMotion::Off => 1,
			ReduceMotion::On => 2,
		};
		if let Some(i) =
			design::segmented(ui, &["Как в системе", "Включены", "Выключены"], selected)
		{
			self.reduce_motion = [ReduceMotion::System, ReduceMotion::Off, ReduceMotion::On][i];
			let system = ui
				.ctx()
				.data(|d| d.get_temp::<bool>(egui::Id::unique("xcord-system-reduced")))
				.unwrap_or(false);
			self.sync_motion(ui.ctx(), system);
			ui.ctx().request_repaint();
		}
		if motion::reduced(ui.ctx()) {
			ui.label(if self.reduce_motion == ReduceMotion::System {
				"Система отключила движение. Выбери «Включены», чтобы разрешить его только в X-Cord."
			} else {
				"Движение фона, частиц и Мио приостановлено."
			});
		}
		ui.add_space(6.);
	}

	pub(super) fn enable_live_motion(&mut self, ctx: &egui::Context) {
		self.sync_backdrop();
		let mut s = state();
		s[2] = 6;
		if self.personal_index().is_none() {
			self.custom_weather = Some(true);
		}
		if s[3] == 0 {
			s[3] = 52;
		}
		if s[4] == 0 {
			s[4] = 44;
		}
		let mut spec = crate::spectrum::get();
		if spec.flow == 0 {
			spec.flow = 48;
		}
		self.update_backdrop(s, spec);
		self.reduce_motion = model::ReduceMotion::Off;
		motion::set_reduced(ctx, false);
		let mut cfg = self.mio_config();
		cfg[4] = 1;
		self.mio_settings = Some(cfg);
		ctx.request_repaint();
	}

	pub(super) fn scene_options(&mut self, ui: &mut Ui) {
		self.personal_options(ui);
		self.motion_options(ui);
		if ui
			.button("Включить снег, кометы и движения Мио")
			.on_hover_text("Разрешает анимации в X-Cord. Сохраняет текущий фон и цвета.")
			.clicked()
		{
			self.enable_live_motion(ui.ctx());
		}
		ui.add_space(8.);
		let mut s = state();
		let mut spec = crate::spectrum::get();
		let initial_weather = [s[2], s[3], s[4]];
		{
			ui.label(design::semibold(ui, "Эффекты в чате", 16.));
			if let Some(i) = design::segmented(
				ui,
				&[
					"Нет",
					"Огни",
					"Снег",
					"Дождь",
					"Звёзды",
					"Кометы",
					"Снег и кометы",
				],
				s[2] as usize,
			) {
				s[2] = i as u8;
				if self.personal_index().is_none() {
					self.custom_weather = Some(true);
				}
				if i != 0 && s[3] == 0 {
					s[3] = 52;
				}
			}
			if s[2] != 0 {
				design::slider_row(ui, "Количество", None, &mut s[3], 0..=100, "%");
				design::slider_row(
					ui,
					"Скорость",
					Some("На нуле движение остановится"),
					&mut s[4],
					0..=100,
					"%",
				);
			}
		}
		if s[2..5] != initial_weather && self.personal_index().is_none() {
			self.custom_weather = Some(true);
		}
		ui.add_space(8.);
		ui.label(design::semibold(ui, "Фон", 16.));
		if let Some(n) = crate::collection::tiles(ui, false) {
			s[0] = n;
			if n != 0 && design::variant() != design::Variant::Standard {
				self.choose_workspace(0, ui.ctx());
			}
			if n >= 7 {
				spec.stops = crate::collection::default_colors(n).map(|c| [c.r(), c.g(), c.b()]);
			}
		}
		ui.add_space(6.);
		ui.label(design::semibold(ui, "Материал интерфейса", 16.));
		self.material(ui);
		if s[0] != 0 {
			crate::collection::canvas_settings(ui, &mut s, &mut spec);
			design::slider_row(ui, "Яркость фона", None, &mut s[1], 0..=100, "%");
		}
		if s[0] != 0 {
			ui.add_space(8.);
			ui.label(design::semibold(ui, "Сообщения", 16.));
			if crate::deck::message_style() != 0 && s[6] != 0 {
				ui.label(
					egui::RichText::new(
						"Сейчас вид сообщений задан макетом. Выбери здесь другой, чтобы заменить его.",
					)
					.size(13.)
					.color(design::palette(ui).muted),
				);
			}
			if let Some(i) = design::segmented(
				ui,
				&["Из темы", "Облака", "Полосы", "Дымка"],
				if crate::deck::message_style() != 0 && s[6] != 0 {
					usize::MAX
				} else {
					s[6] as usize
				},
			) {
				s[6] = i as u8;
				self.use_scene_messages();
				self.reading_preferences.compact_messages = false;
			}
			design::slider_row(ui, "Скругление", None, &mut s[7], 0..=26, " px");
			for (idx, title, desc) in [
				(5, "Обложка звонка", "Панорама вместо обложки темы"),
				(10, "Кольца аватаров", "Ободок в цветах фона"),
				(9, "Подсветка диалогов", "Фон на выбранном чате"),
				(
					8,
					"Панель с цветным акцентом",
					"Для навигации сверху и снизу",
				),
			] {
				let mut value = s[idx] != 0;
				design::switch(ui, title, Some(desc), &mut value);
				s[idx] = u8::from(value);
			}
		}
		ui.add_space(8.);

		if ui.button("Как в демоверсии").clicked() {
			self.apply_collection(14, ui.ctx());
			self.enable_live_motion(ui.ctx());
			return;
		}
		if ui.button("Сбросить сцену").clicked() {
			s = DEFAULT;
			if self.personal_index().is_none() {
				self.custom_weather = Some(false);
			}
			spec = Default::default();
		}
		if s != state() || spec != crate::spectrum::get() {
			self.update_backdrop(s, spec);
			ui.ctx().request_repaint();
		}
	}
	pub(super) fn scene_nav(
		&mut self,
		ui: &mut Ui,
		state: &mut State,
		commands: &mut Vec<Command>,
	) {
		let p = design::palette(ui);
		let dark = ui.visuals().dark_mode;
		let base = if dark { ink() } else { p.sidebar };
		let accent = mix(p.accent, tone(), 0.36);
		(if crate::workspace::style()[6] == 3 && crate::deck::mode() == 0 {
			egui::Panel::bottom("scene-navigation-bottom")
		} else {
			egui::Panel::top("scene-navigation")
		})
		.exact_size(62.)
		.frame(egui::Frame::NONE.fill(base))
		.show_separator_line(false)
		.show(ui, |ui| {
			let bar = ui.max_rect();
			let y = bar.center().y;
			wash(ui, bar, mix(base, accent, 0.12), base, false);
			let brand = Rect::from_center_size(pos2(bar.left() + 37., y), vec2(43., 43.));
			self.brand(ui, brand, state);
			ui.painter().text(
				pos2(bar.left() + 71., y),
				Align2::LEFT_CENTER,
				"X-Cord",
				FontId::new(23., design::semibold_family(ui.ctx())),
				p.text_strong,
			);
			let wide = bar.width() > 1030.;
			let w = if wide { 146. } else { 119. };
			let nav = Rect::from_center_size(
				pos2(
					(bar.center().x - 30.)
						.min(bar.right() - if wide { 300. } else { 220. } - 1.5 * w),
					y,
				),
				vec2(w * 3., 48.),
			);
			ui.painter().rect_filled(nav, 24, mix(base, p.raised, 0.65));
			let selected = if self.pad.open {
				2
			} else if self.nova_servers || self.guild.is_some() {
				1
			} else {
				0
			};
			let pos = ui.ctx().animate_value_with_time(
				ui.scope_id().with("nav-pos"),
				selected as f32,
				motion::time(ui.ctx(), 0.20),
			);
			let active = Rect::from_min_size(nav.min + vec2(pos * w, 0.), vec2(w, 48.)).shrink(4.);
			let colors = crate::spectrum::colors();
			ui.painter().add(crate::spectrum::lacquer(
				active,
				20.,
				colors.map(|c| mix(c, ink(), 0.53)),
				1.,
				0.12,
			));
			ui.painter()
				.add(crate::spectrum::rim(active, 20., 1., colors, 0.93));
			for (i, (icon, title)) in [
				(Icon::Inbox, "Диалоги"),
				(Icon::People, "Серверы"),
				(Icon::Soundboard, "Саундпад"),
			]
			.into_iter()
			.enumerate()
			{
				let r = Rect::from_min_size(nav.min + vec2(i as f32 * w, 0.), vec2(w, 48.));
				let hit = ui.interact(
					r,
					ui.scope_id().with(("scene-nav", i)),
					egui::Sense::click(),
				);
				let c = if selected == i {
					C::WHITE
				} else if hit.hovered() {
					p.text_strong
				} else {
					p.text
				};
				let k = ui.ctx().animate_bool_with_time(
					hit.id.with("rise"),
					hit.hovered(),
					motion::time(ui.ctx(), 0.12),
				);
				let ic = r.center() - vec2(if i == 2 { 42. } else { 38. }, 2. * k);
				if i == 2 {
					let t = if k > 0.1 && !motion::reduced(ui.ctx()) {
						ui.ctx().request_repaint();
						ui.input(|i| i.time as f32) * 7.
					} else {
						0.
					};
					for j in -2..=2 {
						let h = 4. + (j as f32 * 0.8 + t).cos().abs() * 13.;
						ui.painter().rect_filled(
							Rect::from_center_size(ic + vec2(j as f32 * 4., 0.), vec2(2.2, h)),
							1,
							c,
						);
					}
				} else {
					icons::paint(
						ui.painter(),
						icon,
						Rect::from_center_size(ic, vec2(21., 21.)),
						c,
					);
				}
				ui.painter().text(
					r.center() + vec2(13., 0.),
					Align2::CENTER_CENTER,
					title,
					FontId::new(15., design::semibold_family(ui.ctx())),
					c,
				);
				hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
				if hit
					.on_hover_cursor(egui::CursorIcon::PointingHand)
					.clicked()
				{
					match i {
						0 => {
							self.nova_servers = false;
							self.focus_chat = crate::deck::mode() == 3;
							self.pad.open = false;
							if self.guild.is_some() {
								self.open_home(state, commands)
							}
						}
						1 => {
							self.pad.open = false;
							self.nova_servers = !self.nova_servers;
						}
						_ => self.pad.open = !self.pad.open,
					}
				}
			}
			let width = if wide { 127. } else { 43. };
			let studio =
				Rect::from_center_size(pos2(bar.right() - width * 0.5 - 18., y), vec2(width, 42.));
			let hit = ui.interact(studio, ui.scope_id().with("studio"), egui::Sense::click());
			hit.widget_info(|| {
				egui::WidgetInfo::labeled(egui::Role::Button, true, "Студия оформления")
			});
			let c = mix(
				tone(),
				C::WHITE,
				if hit.hovered() || hit.has_focus() {
					0.56
				} else {
					0.36
				},
			);
			ui.painter().rect_filled(studio, 21, c);
			icons::paint(
				ui.painter(),
				Icon::Palette,
				Rect::from_center_size(
					studio.left_center() + vec2(if wide { 26. } else { 21. }, 0.),
					vec2(24., 24.),
				),
				ink(),
			);
			if wide {
				ui.painter().text(
					studio.center() + vec2(14., 0.),
					Align2::CENTER_CENTER,
					"Студия",
					FontId::new(16., design::semibold_family(ui.ctx())),
					ink(),
				);
			}
			if hit
				.on_hover_cursor(egui::CursorIcon::PointingHand)
				.on_hover_text("Студия оформления")
				.clicked()
			{
				self.studio_tab = 6;
				self.studio_open = !self.studio_open;
				self.mio_open = false;
			}
			let button_w = if studio.left() - nav.right() > 220. {
				99.
			} else {
				42.
			};
			self.mio_button(
				ui,
				Rect::from_center_size(
					studio.left_center() - vec2(107. + button_w * 0.5, 0.),
					vec2(button_w, 42.),
				),
			);
			let mut tools = ui.new_child(
				egui::UiBuilder::new()
					.max_rect(Rect::from_center_size(
						studio.left_center() - vec2(59., 0.),
						vec2(100., 44.),
					))
					.layout(egui::Layout::right_to_left(egui::Align::Center)),
			);
			if icons::button(&mut tools, Icon::Gear, 38., "Настройки").clicked() {
				self.settings.open = true;
			}
			if icons::button(&mut tools, Icon::Search, 38., "Поиск").clicked() {
				self.switcher.open(ui.ctx());
			}
		});
	}
}
#[test]
fn scene_bounds() {
	sync(Some([255; 11]));
	assert_eq!(state(), [15, 100, 6, 100, 100, 1, 3, 26, 1, 1, 1]);
	sync(None);
	assert_eq!(state(), DEFAULT);
}
impl MessagingUi {
	pub(super) fn capture_look(&self, ctx: &egui::Context) -> model::SavedAppearance {
		model::SavedAppearance {
			scene: state(),
			spectrum: crate::spectrum::get(),
			style: self.workspace_style.unwrap_or_else(crate::workspace::style),
			chat: crate::studio::look(self.nova_chat),
			kinetic: self.kinetic,
			accent: self.primary_color,
			optics: self.optics,
			glass: self.glass_style,
			flags: self.glass_disabled,
			focus: self.focus_chat,
			mode: match ctx.options(|o| o.theme_preference) {
				egui::ThemePreference::Light => 1,
				egui::ThemePreference::Dark => 2,
				_ => 0,
			},
		}
	}
	pub(super) fn load_look(&mut self, ctx: &egui::Context, look: model::SavedAppearance) {
		self.update_backdrop(look.scene, look.spectrum);
		self.workspace_style = Some(look.style);
		self.nova_chat = Some(look.chat);
		self.kinetic = look.kinetic;
		self.primary_color = look.accent;
		self.optics = look.optics;
		self.glass_style = look.glass;
		self.glass_disabled = look.flags;
		self.focus_chat = look.focus;
		ctx.set_theme(match look.mode {
			1 => egui::ThemePreference::Light,
			2 => egui::ThemePreference::Dark,
			_ => egui::ThemePreference::System,
		});
		self.sync_workspace_style();
		design::set_variant(design::Variant::Standard);
		self.theme_variant_changed = Some(design::Variant::Standard);
		design::set_primary_color(self.primary_color);
		design::set_optics(self.optics);
		design::set_glass_style(self.glass_style);
		design::set_glass_disabled(self.glass_disabled);
		design::apply(ctx);
		ctx.request_repaint();
	}
	pub(super) fn my_looks(&mut self, ui: &mut Ui) {
		let p = design::palette(ui);
		ui.label(design::semibold(ui, "Мои стили", 16.));
		ui.add_space(3.);
		let now = self.capture_look(ui.ctx());
		let width = (ui.available_width() - 12.) / 3.;
		ui.horizontal(|ui| {
			ui.spacing_mut().item_spacing.x = 6.;
			for i in 0..3 {
				let value = self.looks[i];
				let (r, hit) = ui.allocate_exact_size(vec2(width, 37.), egui::Sense::click());
				let on = value == Some(now);
				let name = if value.is_some() {
					format!("Стиль {}", i + 1)
				} else {
					format!("+  Слот {}", i + 1)
				};
				ui.painter().rect_filled(
					r,
					10,
					if on {
						p.selected
					} else if hit.hovered() {
						p.hover
					} else {
						p.surface
					},
				);
				if let Some(v) = value {
					let c = v.accent.map_or(p.accent, |[r, g, b]| C::from_rgb(r, g, b));
					ui.painter()
						.circle_filled(r.left_center() + vec2(14., 0.), 5., c);
				}
				ui.painter().text(
					r.center() + vec2(if value.is_some() { 6. } else { 0. }, 0.),
					Align2::CENTER_CENTER,
					&name,
					FontId::proportional(14.),
					p.text_strong,
				);
				if on || hit.has_focus() {
					ui.painter()
						.rect_stroke(r, 10, (1., p.accent), StrokeKind::Inside);
				}
				hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
				if hit
					.on_hover_cursor(egui::CursorIcon::PointingHand)
					.on_hover_text(if value.is_some() {
						"Применить сохранённый стиль"
					} else {
						"Сохранить текущий вид"
					})
					.clicked()
				{
					if let Some(v) = value {
						self.load_look(ui.ctx(), v);
					} else {
						self.looks[i] = Some(now);
					}
				}
			}
		});
		if self.looks.iter().any(Option::is_some) {
			ui.collapsing("Обновить сохранённые стили", |ui| {
				for i in 0..3 {
					if self.looks[i].is_some() {
						ui.horizontal_wrapped(|ui| {
							ui.label(format!("Стиль {}", i + 1));
							if ui.button("Заменить текущим").clicked() {
								self.looks[i] = Some(now);
							}
							if ui.button("Очистить").clicked() {
								self.looks[i] = None;
							}
						});
					}
				}
			});
		}
		ui.add_space(10.);
	}
}
#[test]
fn appearance_restore() {
	let ctx = egui::Context::default();
	let mut ui = MessagingUi::default();
	ui.scene = Some(DEFAULT);
	ui.kinetic = Some([2, 3, 2, 4, 8, 90, 3]);
	let original = design::primary_color();
	ui.primary_color = Some([128, 65, 191]);
	let before = ui.capture_look(&ctx);
	ui.scene = None;
	ui.primary_color = None;
	ui.kinetic = None;
	ui.load_look(&ctx, before);
	let after = ui.capture_look(&ctx);
	design::set_primary_color(original);
	assert_eq!(before, after);
}
