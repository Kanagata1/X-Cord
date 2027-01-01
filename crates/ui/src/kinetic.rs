use super::{
	MessagingUi, State, design,
	icons::{self, Icon},
	motion,
};
use egui::{Color32 as C, Rect, Shape, Ui, pos2, vec2};
use model::Id;
type Fx = [u8; 7]; // logo, arrival, typing, count, duration in tenths, reach, hue
const DEFAULT: Fx = [1, 1, 1, 3, 7, 85, 3];
thread_local! {static FX:std::cell::Cell<Fx>=const{std::cell::Cell::new(DEFAULT)};}
pub(super) fn sync(raw: Option<Fx>) {
	let mut f = raw.unwrap_or(DEFAULT);
	for (v, (a, b)) in
		f.iter_mut()
			.zip([(0, 2), (0, 3), (0, 3), (1, 9), (3, 16), (20, 110), (0, 3)])
	{
		*v = (*v).clamp(a, b)
	}
	FX.set(f);
}
fn tint(ui: &Ui, i: usize) -> C {
	let p = design::palette(ui);
	match FX.get()[6] {
		1 => C::from_rgb(255, 182, 72),
		2 => C::from_rgb(74, 204, 243),
		3 => [
			C::from_rgb(253, 137, 176),
			C::from_rgb(96, 208, 248),
			C::from_rgb(204, 147, 255),
			C::from_rgb(255, 199, 92),
		][i % 4],
		_ => design::mix(p.accent, p.text_strong, 0.28),
	}
}
impl MessagingUi {
	pub(super) fn brand(&mut self, ui: &mut Ui, r: Rect, state: &State) {
		let f = FX.get();
		let hover = ui
			.interact(r, ui.scope_id().with("brand"), egui::Sense::click())
			.on_hover_text("Показать или скрыть чаты");
		if hover.clicked() {
			self.focus_chat = !self.focus_chat;
		}
		let p = design::palette(ui);
		let animate = f[0] > 0 && !motion::reduced(ui.ctx()) && ui.input(|i| i.focused);
		let phase = if animate {
			ui.input(|i| i.time as f32) * 1.8
		} else {
			0.
		};
		let k = if hover.hovered() {
			1.
		} else {
			0.55 + 0.35 * phase.sin()
		};
		if f[0] > 0 {
			for j in 1..=7 {
				ui.painter().rect_filled(
					r.expand(j as f32 * 1.35),
					12 + j,
					tint(ui, 0).gamma_multiply(0.055 * k),
				);
			}
			if animate {
				ui.ctx()
					.request_repaint_after(std::time::Duration::from_millis(40));
			}
		}
		icons::paint(ui.painter(), Icon::XCord, r, p.text_strong);
		let (friends, requests) = if crate::interface_tweaks::on(
			ui.ctx(),
			extensions::InterfaceTweak::HiddenRequestCounts,
		) {
			(0, 0)
		} else {
			state.home_request_parts()
		};
		let title = crate::notifications::home_request_label(friends, requests);
		hover.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &title));
		crate::notifications::rail_badge(
			ui,
			hover.id,
			r.expand2(vec2(0., 4.)),
			friends.saturating_add(requests),
			p.base,
		);
		if f[0] == 2 {
			for i in 0..3 {
				let t = phase + i as f32 * 2.094;
				let c = r.center() + vec2(t.cos() * 22., t.sin() * 21.);
				jewel(ui.painter(), c, 4., t, tint(ui, i), 1, 1.);
			}
		}
	}
	pub(super) fn effect_options(&mut self, ui: &mut Ui) {
		let mut f = FX.get();
		self.motion_options(ui);
		for (i, title, choices) in [
			(0, "Эмблема X-Cord", &["Нет", "Сияние", "Искры"][..]),
			(
				1,
				"Входящее сообщение",
				&["Нет", "Волна", "Рамка", "Искры"][..],
			),
			(
				2,
				"При наборе текста",
				&["Нет", "Звёзды", "Грани", "Кометы"][..],
			),
			(6, "Цвет эффектов", &["Тема", "Мёд", "Лёд", "Микс"][..]),
		] {
			ui.add_space(10.);
			ui.label(design::semibold(ui, title, 15.));
			if let Some(n) = design::segmented(ui, choices, f[i] as usize) {
				f[i] = n as u8;
			}
		}
		design::slider_row(ui, "Частицы", None, &mut f[3], 1..=9, "");
		design::slider_row(ui, "Дальность", None, &mut f[5], 20..=110, " px");
		design::slider_row(
			ui,
			"Длительность",
			Some("В десятых долях секунды"),
			&mut f[4],
			3..=16,
			"",
		);
		if ui.button("Отключить эффекты").clicked() {
			f[..3].fill(0);
			let mut scene = crate::scene::state();
			scene[2] = 0;
			if self.personal_index().is_none() {
				self.custom_weather = Some(true);
			}
			let mut palette = crate::spectrum::get();
			palette.flow = 0;
			self.update_backdrop(scene, palette);
		}
		if ui.button("Вернуть стандартные").clicked() {
			f = DEFAULT;
			let mut palette = crate::spectrum::get();
			palette.flow = model::Spectrum::default().flow;
			self.update_backdrop(crate::scene::state(), palette);
		}
		if f != FX.get() {
			self.kinetic = Some(f);
			sync(Some(f));
			ui.ctx().request_repaint();
		}
		let (r, hit) =
			ui.allocate_exact_size(vec2(ui.available_width(), 118.), egui::Sense::click());
		let p = design::palette(ui);
		ui.painter().rect_filled(r, 12, p.chat);
		ui.painter().text(
			r.center_bottom() - vec2(0., 15.),
			egui::Align2::CENTER_CENTER,
			"Нажмите для проверки",
			egui::FontId::proportional(14.),
			p.text,
		);
		let key = ui.scope_id().with("fx-demo");
		let now = ui.input(|i| i.time);
		if hit.clicked() {
			ui.data_mut(|d| d.insert_temp(key, now));
		}
		if let Some(start) = ui.data(|d| d.get_temp::<f64>(key)) {
			let t = (now - start) as f32 * 10. / f[4] as f32;
			if t < 1. && !motion::reduced(ui.ctx()) {
				let colors = std::array::from_fn(|i| tint(ui, i));
				burst(
					&ui.painter_at(r),
					r.center_bottom() - vec2(0., 24.),
					t,
					1,
					f,
					&colors,
				);
				arrival(ui, r, Some((Id(1), t)), Id(1));
				ui.ctx().request_repaint();
			}
		}
	}
}
// A double pyramid over a five-pointed star or a cut crystal. Rotate the
// vertices around the vertical axis, project, then light each visible facet.
fn jewel(p: &egui::Painter, c: egui::Pos2, r: f32, t: f32, color: C, kind: u8, a: f32) {
	if r < 0.55 || a < 0.015 {
		return;
	}
	let shadow = C::from_rgb(28, 16, 67);
	if kind == 3 {
		p.circle_filled(c, r * 0.83, shadow.gamma_multiply(a * 0.42));
		p.circle_filled(c, r * 0.66, color.gamma_multiply(a));
		p.circle_filled(
			c - vec2(r * 0.14, r * 0.11),
			r * 0.34,
			C::WHITE.gamma_multiply(a),
		);
		return;
	}
	let star = kind == 1;
	let n = if star { 10 } else { 6 };
	let (sy, cy) = (1.03 * t.sin()).sin_cos();
	let roll = t * 0.42;
	let point = |i: usize| {
		let angle =
			i as f32 * std::f32::consts::TAU / n as f32 + roll - std::f32::consts::FRAC_PI_2;
		let radius = if star && i % 2 == 1 { 0.47 } else { 1. };
		let (y, x) = angle.sin_cos();
		let x = x * radius;
		let z = -x * sy;
		(c + vec2(x * cy, y * radius) * r / (1. - z * 0.18), z)
	};
	let top = c + vec2(0.26 * sy, -0.062) * r;
	let mut mesh = egui::Mesh::default();
	let mut outline = Vec::with_capacity(n);
	let mut prev = point(0);
	for j in 0..n {
		let here = prev;
		let next = point(j + 1);
		prev = next;
		outline.push(here.0);
		// Normal of this facet in camera space. Each side catches the light
		// separately as the star rotates; the outline stays legible on white.
		let u = (here.0 - top) / r;
		let v = (next.0 - top) / r;
		let z = here.1 - 0.26 * cy;
		let w = next.1 - 0.26 * cy;
		let nx = u.y * w - v.y * z;
		let ny = v.x * z - u.x * w;
		let nz = u.x * v.y - u.y * v.x;
		let lum = ((-0.41 * nx - 0.72 * ny + 0.57 * nz)
			/ (nx * nx + ny * ny + nz * nz).sqrt().max(0.001))
		.clamp(-1., 1.);
		let shade = if lum > 0. {
			design::mix(color, C::WHITE, lum.powi(3) * 0.82)
		} else {
			design::mix(color, shadow, -lum * 0.81)
		};
		let idx = mesh.vertices.len() as u32;
		mesh.colored_vertex(top, design::mix(shade, C::WHITE, 0.64).gamma_multiply(a));
		mesh.colored_vertex(here.0, shade.gamma_multiply(a));
		mesh.colored_vertex(next.0, design::mix(shade, color, 0.28).gamma_multiply(a));
		mesh.add_triangle(idx, idx + 1, idx + 2);
	}
	p.add(Shape::closed_line(
		outline.clone(),
		(2.3, shadow.gamma_multiply(a * 0.65)),
	));
	p.add(Shape::mesh(mesh));
	p.add(Shape::closed_line(
		outline,
		(0.8, design::mix(color, C::WHITE, 0.56).gamma_multiply(a)),
	));
}

fn burst(p: &egui::Painter, c: egui::Pos2, t: f32, seed: usize, f: Fx, colors: &[C; 4]) {
	if f[2] == 0 || !(0.0..1.0).contains(&t) {
		return;
	}
	let n = usize::from(f[3]);
	let reach = f32::from(f[5]);
	let clip = p.clip_rect();
	// With only a few typed letters there is no room on the left. Fan the
	// particles into the conversation instead of losing half to the clip.
	let left = (c.x - clip.left() - 14.).clamp(0., reach * 0.82);
	let right = (clip.right() - c.x - 14.).clamp(0., reach * 0.82);
	let a = (1. - t.powi(3)).clamp(0., 1.);
	for i in 0..n {
		let phase = (i as f32 * 2.39996 + seed as f32 * 1.871) % std::f32::consts::TAU;
		let lane = if n == 1 {
			0.5 + 0.23 * phase.cos()
		} else {
			(i as f32 + 0.5 + 0.25 * phase.sin()) / n as f32
		};
		let drift = (left + right) * lane - left;
		let height = 0.86 + 0.27 * phase.cos();
		let trajectory = |u: f32| {
			c + vec2(
				drift * (1. - (1. - u).powi(3)) + 5. * (u * 4.8 + phase).sin() * u,
				-(u * (2.08 - u * 1.30) * reach * height),
			)
		};
		let at = trajectory(t);
		let shade = colors[(seed + i) % 4];
		let size = (9.2 + phase.sin() * 2.2 + if i == 0 { 2.8 } else { 0. })
			* (0.32 + 0.68 * (t * 7.).min(1.))
			* (1. - t.powi(2) * 0.66);
		if !clip.expand(18.).contains(at) {
			continue;
		}
		// Comets follow their actual motion, not a fixed diagonal.
		if f[2] == 3 {
			for j in 1..=6 {
				let u = j as f32 / 6.;
				p.circle_filled(
					trajectory((t - 0.16 * u).max(0.)),
					size * (0.6 - 0.48 * u),
					shade.gamma_multiply((0.55 - 0.44 * u) * a),
				);
			}
		}
		p.circle_filled(at, size * 1.7, shade.gamma_multiply(0.10 * a));
		p.circle_filled(at, size * 1.18, shade.gamma_multiply(0.17 * a));
		jewel(p, at, size, phase + 4.9 * t, shade, f[2], a);
		let flash = (1. - (t - 0.3 - 0.15 * phase.sin()).abs() * 6.).max(0.);
		if flash > 0. {
			let glint = at - vec2(size * 0.48, size * 0.63);
			for v in [vec2(0., 5.), vec2(3.2, 0.)] {
				p.line_segment(
					[glint - v * flash, glint + v * flash],
					(1.15, C::WHITE.gamma_multiply(flash * a)),
				);
			}
		}
	}
}

const MAX_BURSTS: usize = 4;
#[derive(Clone, Default)]
struct Trails {
	starts: Vec<(f64, egui::Pos2, usize)>,
	last_frame: Option<u64>,
}

fn inserted_text(e: &egui::Event) -> bool {
	match e {
		egui::Event::Text(s) | egui::Event::Ime(egui::ImeEvent::Commit(s)) => {
			!s.is_empty() && s != "\r" && s != "\n"
		}
		_ => false,
	}
}
pub(super) fn typing(ui: &Ui, out: &egui::text_edit::TextEditOutput, channel: Id) {
	let f = FX.get();
	let ctx = ui.ctx();
	let key = out.response.id.with(("trails", channel));
	// Keep the widget-local focus test: text edits can be committed on the
	// same input pass that focus changes at the OS level.
	let visible = out
		.text_clip_rect
		.intersect(ui.clip_rect())
		.intersect(ctx.content_rect());
	if f[2] == 0
		|| motion::reduced(ctx)
		|| !visible.is_positive()
		|| !ctx.memory(|m| m.has_focus(out.response.id))
	{
		ctx.data_mut(|d| d.remove::<Trails>(key));
		return;
	}
	let now = ui.input(|i| i.time);
	let frame = ctx.cumulative_frame_nr();
	let mut trails = ctx
		.data_mut(|d| d.remove_temp::<Trails>(key))
		.unwrap_or_default();
	let duration = f64::from(f[4]) / 10.;
	trails
		.starts
		.retain(|(start, _, _)| now >= *start && now - start < duration);
	if out.response.changed()
		&& trails.last_frame != Some(frame)
		&& ui.input(|i| i.events.iter().any(inserted_text))
		&& let Some(cursor) = out.cursor_range.or_else(|| out.state.cursor.char_range())
	{
		let caret = out.galley.pos_from_cursor(cursor.primary).center() + out.galley_pos.to_vec2();
		// Keep the text readable even at the beginning of a new line.
		let anchor = pos2(
			caret.x.clamp(visible.left(), visible.right()),
			caret.y.clamp(visible.top(), visible.bottom()) - 11.,
		);
		trails.last_frame = Some(frame);
		if trails.starts.len() >= MAX_BURSTS {
			trails.starts.remove(0);
		}
		trails.starts.push((now, anchor, (frame % 991) as usize));
	}
	if trails.starts.is_empty() {
		return;
	}
	// The composer is laid out *before* the timeline. A normal UI painter
	// would be covered by the timeline or clipped inside the draft's panel.
	// This layer owns no widgets, and stays below menus, popups and tooltips.
	let clip = Rect::from_min_max(
		pos2(
			visible.left() - 28.,
			visible.top() - f32::from(f[5]) * 1.2 - 36.,
		),
		visible.max + vec2(12., 0.),
	);
	let layer = egui::LayerId::new(egui::Order::Middle, key);
	let p = ctx.layer_painter(layer).with_clip_rect(clip);
	let colors = std::array::from_fn(|i| tint(ui, i));
	// Keep the newest sparkle crisp. Thin older bursts while typing quickly
	// so they leave room to read the incoming message above the draft.
	for (age, (start, c, seed)) in trails.starts.iter().rev().enumerate() {
		let mut fx = f;
		if age > 0 {
			fx[3] = fx[3].div_ceil(2);
		}
		let mut trail = p.clone();
		trail.set_opacity([1., 0.78, 0.5, 0.28][age]);
		burst(
			&trail,
			*c,
			((now - start) / duration) as f32,
			*seed,
			fx,
			&colors,
		);
	}
	ctx.data_mut(|d| d.insert_temp(key, trails));
	ctx.request_repaint();
}
#[derive(Default, Clone)]
struct Watch {
	channel: Option<Id>,
	last: Option<Id>,
	pulse: Option<(Id, f64)>,
}
pub(super) fn observe(ui: &Ui, state: &State) -> Option<(Id, f32)> {
	let key = egui::Id::unique("incoming-fx");
	let mut w = ui
		.data_mut(|d| d.remove_temp::<Watch>(key))
		.unwrap_or_default();
	let now = ui.input(|i| i.time);
	let latest = state.timeline.iter().next_back();
	if state.selected != w.channel {
		w = Watch {
			channel: state.selected,
			..Default::default()
		};
	}
	if let Some(m) = latest {
		if w.last.is_some_and(|id| m.id > id)
			&& state.user.as_ref().is_some_and(|u| m.author.id != u.id)
		{
			w.pulse = Some((m.id, now));
		}
		w.last = w.last.max(Some(m.id));
	}
	let result = w
		.pulse
		.map(|(id, start)| (id, (now - start) as f32 * 10. / FX.get()[4] as f32))
		.filter(|(_, t)| *t < 1.);
	ui.data_mut(|d| d.insert_temp(key, w));
	result
}
pub(super) fn arrival(ui: &Ui, r: Rect, pulse: Option<(Id, f32)>, id: Id) {
	let Some((target, t)) = pulse else {
		return;
	};
	let f = FX.get();
	if id != target || f[1] == 0 || motion::reduced(ui.ctx()) || !ui.is_rect_visible(r) {
		return;
	}
	let p = ui.painter();
	let a = 1. - t * t;
	let tone = tint(ui, 0);
	let r = r.shrink(3.);
	match f[1] {
		1 => {
			let mut b = r;
			b.max.x = r.left() + r.width() * (1. - (1. - t).powi(3));
			p.rect_filled(b, 6, tone.gamma_multiply(a * 0.15));
			p.vline(b.right(), b.y_range(), (2., tone.gamma_multiply(a)));
		}
		2 => {
			p.rect_stroke(
				r,
				10,
				(1.8, tone.gamma_multiply(a)),
				egui::StrokeKind::Inside,
			);
		}
		_ => {
			for i in 0..f[3] as usize {
				let theta = i as f32 * 2.4;
				jewel(
					p,
					r.right_center() + vec2(-35. - t * theta.cos() * 28., theta.sin() * t * 26.),
					6.,
					theta + 5. * t,
					tint(ui, i),
					1,
					a,
				);
			}
		}
	}
	ui.ctx().request_repaint();
}
#[test]
fn bounded_effects() {
	sync(Some([255; 7]));
	assert_eq!(FX.get(), [2, 3, 3, 9, 16, 110, 3]);
	sync(None);
}

#[test]
fn arrival_skips_history_and_self() {
	let ctx = egui::Context::default();
	let mut state = test_support::demo_state();
	let channel = Id(22);
	state.gateway_connected = true;
	state.auth = client_core::auth::AuthState::Authenticated;
	let Some(client_core::Command::History { request, .. }) = state.select(channel) else {
		panic!()
	};
	state.apply(client_core::Envelope {
		generation: state.generation,
		event: client_core::Event::History {
			channel,
			request,
			older: false,
			messages: vec![test_support::message(1100, channel)],
		},
	});
	let tick = |s: &State| {
		let mut pulse = None;
		let _ = ctx.run_ui(Default::default(), |ui| pulse = observe(ui, s));
		pulse.map(|x| x.0)
	};
	assert_eq!(tick(&state), None);
	for id in [1101, 1102] {
		let mut m = test_support::message(id, channel);
		m.author = if id == 1101 {
			state.user.clone().unwrap()
		} else {
			state.channel(channel).unwrap().recipients[0].clone()
		};
		state.apply(client_core::Envelope {
			generation: state.generation,
			event: client_core::Event::Message(m),
		});
		assert_eq!(tick(&state), if id == 1101 { None } else { Some(Id(id)) });
	}
}
#[test]
fn typing_requires_text_and_respects_motion() {
	let ctx = egui::Context::default();
	let mut text = String::new();
	for step in 0..3 {
		let mut input = egui::RawInput {
			time: Some(step as f64 + 1.),
			..Default::default()
		};
		if step > 0 {
			input.events.push(egui::Event::Text("Я".into()));
		}
		motion::set_reduced(&ctx, step == 2);
		let _ = ctx.run_ui(input, |ui| {
			let out = egui::TextEdit::multiline(&mut text).show(ui);
			out.response.request_focus();
			typing(ui, &out, Id(22));
			let key = out.response.id.with(("trails", Id(22)));
			let active = ui
				.data(|d| d.get_temp::<Trails>(key))
				.is_some_and(|t| !t.starts.is_empty());
			assert_eq!(active, step == 1);
		});
	}
}

#[test]
fn typing_reaches_above_the_input_after_timeline_paints_and_decays() {
	sync(None);
	let ctx = egui::Context::default();
	let mut buffer = String::new();
	let mut tick = |time: f64, events: Vec<egui::Event>| {
		let mut active = 0;
		let mut top = 0.;
		let marker = C::from_rgb(35, 47, 51);
		let output = ctx.run_ui(
			egui::RawInput {
				screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(460., 310.))),
				time: Some(time),
				focused: true,
				events,
				..Default::default()
			},
			|ui| {
				ui.add_space(212.);
				let out = egui::TextEdit::multiline(&mut buffer)
					.desired_rows(1)
					.show(ui);
				out.response.request_focus();
				top = out.text_clip_rect.top();
				let key = out.response.id.with(("trails", Id(22)));
				typing(ui, &out, Id(22));
				active = ui
					.data(|d| d.get_temp::<Trails>(key))
					.map_or(0, |t| t.starts.len());
				// In the application the central panel draws its opaque background
				// after the bottom composer has already emitted the particles.
				ui.painter().rect_filled(
					Rect::from_min_max(pos2(0., 0.), pos2(460., top)),
					0,
					marker,
				);
			},
		);
		let marker = output
			.shapes
			.iter()
			.position(|v| matches!(&v.shape,Shape::Rect(r) if r.fill==marker))
			.unwrap();
		let visible = output.shapes.iter().skip(marker + 1).any(|s| {
			let Shape::Mesh(m) = &s.shape else {
				return false;
			};
			m.vertices.len() == 30
				&& m.vertices
					.iter()
					.any(|v| v.pos.y < top - 26. && s.clip_rect.contains(v.pos))
		});
		(active, visible)
	};
	assert_eq!(tick(0., vec![]), (0, false));
	assert_eq!(tick(0.01, vec![egui::Event::Text("Я".into())]).0, 1);
	assert_eq!(tick(0.03, vec![egui::Event::Text("р".into())]).0, 2);
	assert_eq!(tick(0.31, vec![]), (2, true));
	assert_eq!(tick(2., vec![]), (0, false));
	assert_eq!(
		tick(2.1, vec![egui::Event::Paste("вставлено".into())]),
		(0, false)
	);
	sync(Some([0, 0, 0, 4, 8, 66, 0]));
	assert_eq!(tick(2.2, vec![egui::Event::Text("я".into())]), (0, false));
	sync(None);
}

#[test]
fn typing_accepts_committed_ime_without_preedit_or_paste() {
	use egui::{Event, ImeEvent};
	assert!(inserted_text(&Event::Ime(ImeEvent::Commit("Ю".into()))));
	assert!(!inserted_text(&Event::Ime(ImeEvent::Preedit {
		text: "Ю".into(),
		active_range_chars: None
	})));
	assert!(!inserted_text(&Event::Paste("строка".into())));
	assert!(!inserted_text(&Event::Text("\n".into())));
}

#[cfg(feature = "demo")]
impl MessagingUi {
	/// Wait for the actual draft editor before injecting a synthetic key.
	pub fn preview_focus_input(&mut self, ctx: &egui::Context) -> bool {
		let focused = self
			.composer_undo
			.is_some_and(|(_, _, id)| ctx.memory(|m| m.has_focus(id)));
		if !focused {
			self.focus_switched_composer = true;
		}
		focused
	}
}
