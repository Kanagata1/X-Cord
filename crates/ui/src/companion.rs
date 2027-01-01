//! Offline assistant. Only explicit commands can change the current workspace.
//! Replies use built-in sentences and counts. Message playback is delegated to
//! the DM reader. Neither feature uses audio input.
use super::{
	MessagingUi, State,
	collection::{NAMES, ORDER},
	companion_voice::Voice,
	design::{self, mix},
	icons::{self, Icon},
	mio_model::{self, Gesture, Pose},
	motion, scene, spectrum,
};
use egui::{Align2, Color32 as C, FontId, Rect, Sense, StrokeKind, Ui, pos2, vec2};
use std::time::{Duration, Instant};

const HELLO: &str =
	"Привет, я Мио! Нажми на меня или напиши «Подмигни». Могу сменить тему и поставить таймер.";
const STILL_HELLO: &str = "Привет, я Мио! Могу сменить тему, открыть саундпад и поставить таймер.";
// Skin, volume, rate (+4), speak on reply, idle animation.
const DEFAULT: [u8; 5] = [0, 72, 4, 0, 1];
const SKINS: [&str; 3] = ["Сирень", "Пудра", "Графит"];

// Only populate visible frames. Reuse an entire cycle without repeatedly
// rasterising the model on the UI thread, including when the window is idle.
const DOCK_FRAMES: usize = 48;
#[derive(Default)]
struct DockFrames {
	skin: u8,
	textures: Vec<Option<egui::TextureHandle>>,
}
impl DockFrames {
	fn icon(&mut self, ui: &Ui, skin: u8, animated: bool) -> egui::TextureId {
		if skin != self.skin {
			self.textures.clear();
			self.skin = skin;
		}
		let (now, focused) = ui.input(|i| (i.time, i.focused));
		let index = if animated {
			let step = if focused { 1 } else { 2 };
			let tick = now * 10. / step as f64;
			ui.ctx().request_repaint_after(Duration::from_secs_f64(
				((1. - tick.fract()) * 0.1 * step as f64).max(0.008),
			));
			(tick.floor() as usize * step) % DOCK_FRAMES
		} else {
			DOCK_FRAMES
		};
		self.textures.resize_with(DOCK_FRAMES + 1, || None);
		self.textures[index]
			.get_or_insert_with(|| {
				let pose = if animated {
					Pose::dock(index as f32 / DOCK_FRAMES as f32)
				} else {
					Pose::default()
				};
				ui.ctx().load_texture(
					"mio-button",
					pixels(90, skin, pose),
					egui::TextureOptions::LINEAR,
				)
			})
			.id()
	}
}

#[derive(Default)]
pub(super) struct Assistant {
	voice: Voice,
	portrait: Option<egui::TextureHandle>,
	last_frame: Option<(f64, u8, bool, usize)>,
	gaze: egui::Vec2,
	gesture: Option<(Gesture, Option<f64>)>,
	taps: usize,
	dock: DockFrames,
	reply: String,
	input: String,
	settings: bool,
	timer: Option<Instant>,
	alert: bool,
	was_open: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
	Welcome,
	Next,
	Look(u8),
	Studio,
	Pad,
	Summary,
	Focus(u64),
	Cancel,
	Help,
	Voice,
	Quiet,
	React(Gesture),
	Read,
}

fn command(text: &str) -> Action {
	let s = text.trim().to_lowercase().replace('ё', "е");
	let any = |words: &[&str]| words.iter().any(|w| s.contains(w));
	if any(&[
		"отмен",
		"сброс",
		"останови таймер",
		"выключи таймер",
		"стоп таймер",
	]) {
		return Action::Cancel;
	}
	if any(&[
		"молчи",
		"тише",
		"без звука",
		"тихо",
		"выключи голос",
		"не говори",
		"стоп",
	]) {
		return Action::Quiet;
	}
	if any(&["голос", "озвуч", "говори"]) {
		return Action::Voice;
	}
	for (gesture, words) in [
		(Gesture::Wink, &["подмиг", "моргни"][..]),
		(Gesture::Dance, &["потанц", "танцуй", "станцуй"][..]),
		(Gesture::Smile, &["улыб", "смешно"][..]),
		(Gesture::Nod, &["кивни", "поклонись"][..]),
		(Gesture::Wave, &["помаши", "махни", "помахай"][..]),
	] {
		if any(words) {
			return Action::React(gesture);
		}
	}
	if any(&["фокус", "таймер", "минут", "помодоро", "помидор"]) {
		let minutes = s
			.split(|c: char| !c.is_ascii_digit())
			.find_map(|w| w.parse::<u64>().ok())
			.unwrap_or(25);
		return Action::Focus(minutes.clamp(1, 120));
	}
	if any(&["саунд", "звук", "soundpad", "пэд"]) {
		return Action::Pad;
	}
	if any(&[
		"прочти последнее",
		"прочитай последнее",
		"прочесть последнее",
	]) {
		return Action::Read;
	}
	if any(&["сводк", "чат", "нового", "прочитан", "черновик"]) {
		return Action::Summary;
	}
	for &n in &ORDER {
		if s.contains(&NAMES[n as usize].to_lowercase()) {
			return Action::Look(n);
		}
	}
	if any(&["студи", "настройк"]) {
		return Action::Studio;
	}
	if any(&["светл"]) {
		return Action::Look(5);
	}
	if any(&["темн"]) {
		return Action::Look(14);
	}
	if any(&["фон", "обои", "образ", "смен", "друг", "тем", "оформлен"])
	{
		return Action::Next;
	}
	if any(&["привет", "здравств", "мио", "кто ты"]) {
		return Action::Welcome;
	}
	Action::Help
}

fn next_look(n: u8) -> u8 {
	ORDER
		.iter()
		.position(|v| *v == n)
		.map(|i| ORDER[(i + 1) % ORDER.len()])
		.unwrap_or(ORDER[0])
}
fn clock(end: Instant) -> String {
	let secs = end
		.saturating_duration_since(Instant::now())
		.as_secs_f32()
		.ceil() as u64;
	format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn pixels(n: usize, skin: u8, pose: Pose) -> egui::ColorImage {
	let bytes = mio_model::render(n, pose, skin.into());
	egui::ColorImage::from_rgba_unmultiplied([n, n], &bytes)
}

fn animated(cfg: [u8; 5], ctx: &egui::Context) -> bool {
	cfg[4] > 0 && !motion::reduced(ctx)
}

impl Assistant {
	fn react(&mut self, gesture: Gesture) {
		self.gesture = Some((gesture, None));
		self.last_frame = None;
	}
	fn tap(&mut self) {
		let order = [
			Gesture::Wink,
			Gesture::Wave,
			Gesture::Dance,
			Gesture::Smile,
			Gesture::Nod,
		];
		self.react(order[self.taps]);
		self.taps = (self.taps + 1) % order.len();
	}
	fn message(&self, moving: bool) -> &str {
		if self.reply.is_empty() {
			if moving { HELLO } else { STILL_HELLO }
		} else {
			&self.reply
		}
	}
	fn say(&mut self, cfg: [u8; 5], ctx: &egui::Context, soft: bool) {
		let reply = self.message(animated(cfg, ctx)).to_owned();
		self.voice
			.speak_tuned(&reply, cfg[1], cfg[2] as i8 - 4, soft);
	}
	fn hero(&mut self, ui: &mut Ui, cfg: [u8; 5], height: f32) {
		let (r, hit) =
			ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
		if !ui.is_rect_visible(r) {
			return;
		}
		let enabled = animated(cfg, ui.ctx());
		hit.widget_info(|| {
			egui::WidgetInfo::labeled(egui::Role::Button, enabled, "Показать жест Мио")
		});
		if enabled && hit.clicked() {
			self.tap();
		}
		if !motion::visible_window(ui.ctx()) {
			return;
		}
		let skin = cfg[0];
		let speaking = self.voice.speaking();
		let moving = enabled;
		let (now, focused) = ui.input(|i| (i.time, i.focused));
		let t = if moving {
			now.rem_euclid(3600.) as f32
		} else {
			0.
		};
		// Start at the first visible frame, even after a slow window or tab transition.
		// The production window and demo both use egui's monotonic clock.
		let reaction = self
			.gesture
			.as_mut()
			.map(|(g, start)| {
				let age = (now - *start.get_or_insert(now)).max(0.) as f32;
				(*g, age)
			})
			.filter(|(g, age)| moving && *age < g.duration());
		if reaction.is_none() {
			self.gesture = None;
		}
		let interval = if !focused {
			0.10
		} else if speaking || reaction.is_some() || hit.hovered() || hit.dragged() {
			1. / 30.
		} else {
			1. / 24.
		};
		let size = height.min(r.width() - 12.).max(1.);
		// Avoid rerasterising on tiny resize changes. Keep supersampling bounded
		// on high-DPI displays and only wake the painter while the portrait is visible.
		let side = ((size * ui.ctx().pixels_per_point() * 1.22 / 32.).ceil() as usize * 32)
			.clamp(160, 384);
		let active = moving;
		if self.last_frame.is_none_or(|(last, k, m, n)| {
			skin != k
				|| m != active
				|| side != n
				|| (moving && (now < last || now - last + 0.0001 >= interval))
		}) {
			let dest = hit
				.interact_pointer_pos()
				.or_else(|| hit.hover_pos())
				.filter(|_| moving && focused)
				.map(|pos| {
					((pos - r.center()) / height * 0.91).clamp(vec2(-0.49, -0.23), vec2(0.49, 0.23))
				})
				.unwrap_or_else(|| vec2(-0.04 + 0.22 * (t * 1.13).sin(), 0.085 * (t * 1.58).cos()));
			let dt = self
				.last_frame
				.map_or(0.034, |(last, ..)| (now - last).clamp(0., 0.12) as f32);
			self.gaze = if moving {
				self.gaze + (dest - self.gaze) * (1. - (-11. * dt).exp())
			} else {
				egui::Vec2::ZERO
			};
			let pose = if moving {
				Pose::sample(
					t,
					[self.gaze.x, self.gaze.y],
					(self.gaze.x - dest.x) * 0.43,
					speaking,
					reaction,
				)
			} else {
				Pose::default()
			};
			let image = pixels(side, skin, pose);
			if let Some(texture) = &mut self.portrait {
				texture.set(image, egui::TextureOptions::LINEAR)
			} else {
				self.portrait = Some(ui.ctx().load_texture(
					"mio-3d",
					image,
					egui::TextureOptions::LINEAR,
				))
			}
			self.last_frame = Some((now, skin, active, side));
		}
		if moving {
			let elapsed = self
				.last_frame
				.map_or(0., |(last, ..)| (now - last).max(0.));
			ui.ctx()
				.request_repaint_after(Duration::from_secs_f64((interval - elapsed).max(0.004)))
		}
		let palette = match skin {
			1 => [0x311a36, 0xab4774, 0x662457, 0x30204f],
			2 => [0x19112b, 0x855140, 0x352354, 0x1d192b],
			_ => [0x192753, 0x424197, 0x563592, 0x201e50],
		}
		.map(|v| C::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
		let p = ui.painter_at(r);
		p.add(spectrum::lacquer(r, 22., palette, 1., 0.12));
		let accent = [
			C::from_rgb(112, 252, 250),
			C::from_rgb(255, 201, 175),
			C::from_rgb(255, 207, 95),
		][skin as usize];
		let mid = r.center();
		for i in 0..7 {
			p.circle_filled(
				mid,
				(0.48 - i as f32 * 0.045) * size,
				accent.gamma_multiply(0.042),
			);
		}
		for i in 0..38 {
			let x = (i * 167 + 31) % 97;
			let y = (i * 253 + 15) % 101;
			let point = r.min
				+ vec2(
					14. + (r.width() - 28.) * x as f32 / 97.,
					13. + (height - 26.) * y as f32 / 101.,
				);
			let c = C::WHITE.gamma_multiply(0.41 + 0.31 * (i as f32 + t * 1.9).cos());
			if i % 7 == 0 {
				icons::paint(
					&p,
					Icon::Sparkle,
					Rect::from_center_size(point, vec2(13., 13.)),
					c,
				)
			} else {
				p.circle_filled(point, if i % 3 == 0 { 1.4 } else { 0.75 }, c);
			}
		}
		for i in 0..2 {
			let at = |a: f32| {
				mid + vec2(
					0.505 * a.cos(),
					0.23 * a.sin() + (i as f32 - 0.5) * 0.59 * a.cos(),
				) * size
			};
			p.add(egui::Shape::line(
				(0..=64)
					.map(|j| at(j as f32 * std::f32::consts::TAU / 64.))
					.collect(),
				(0.95, accent.gamma_multiply(0.36)),
			));
			let point = at(t * 0.37 + i as f32 * 3.0);
			p.circle_filled(point, 7., accent.gamma_multiply(0.16));
			p.circle_filled(point, 2.7, accent);
		}
		let face = Rect::from_center_size(mid, vec2(size, size));
		p.image(
			self.portrait.as_ref().unwrap().id(),
			face,
			Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
			C::WHITE,
		);
		// Brief sparks at the edge of the portrait, never in front of the eyes.
		if let Some((gesture, age)) = reaction {
			let progress = age / gesture.duration();
			let alpha = (progress * std::f32::consts::PI).sin();
			let speed = if gesture == Gesture::Dance { 9. } else { 2.3 };
			for j in 0..6 {
				let angle = (j as f32 + 0.5) * std::f32::consts::TAU / 6.;
				let spread = 0.40 + 0.036 * (angle + speed * age).cos();
				let at = mid + vec2(angle.cos(), angle.sin()) * size * spread;
				let radius = (2.8 + (age * 10. + angle).cos()) * alpha;
				let c = if j % 2 == 0 { accent } else { C::WHITE };
				p.circle_filled(at, radius * 2.7, c.gamma_multiply(0.13 * alpha));
				for direction in [vec2(1., 0.), vec2(0., 1.4)] {
					p.line_segment(
						[at - direction * radius, at + direction * radius],
						(1.7, c.gamma_multiply(alpha)),
					);
				}
			}
		}
		p.add(spectrum::rim(
			r,
			22.,
			1.,
			[accent, C::WHITE, palette[1], accent],
			0.65,
		));
		if speaking {
			for j in -2..=2 {
				let center = r.left_bottom() + vec2(32. + j as f32 * 5., -25.);
				let h = 8. + 9. * (t * 13. + j as f32).sin().abs();
				p.rect_filled(Rect::from_center_size(center, vec2(3., h)), 2, accent);
			}
		}
		if enabled {
			hit.on_hover_cursor(egui::CursorIcon::PointingHand)
				.on_hover_text("Нажми на Мио, чтобы увидеть новый жест");
		} else {
			hit.on_hover_text("Движение отключено");
		}
	}
}

fn tabs(ui: &mut Ui, settings: &mut bool) {
	let p = design::palette(ui);
	let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::hover());
	let label = if r.width() < 245. {
		"Голос"
	} else {
		"Образ и голос"
	};
	ui.painter().rect_filled(r, 14, mix(p.raised, p.base, 0.65));
	let width = (r.width() - 6.) * 0.5;
	for (right, icon, name) in [
		(false, Icon::Bubble, "Команды"),
		(true, Icon::Sliders, label),
	] {
		let tab = Rect::from_min_size(
			r.min + vec2(if right { width + 3. } else { 3. }, 3.),
			vec2(width, 34.),
		);
		let hit = ui.interact(tab, ui.scope_id().with(("mio-tab", right)), Sense::click());
		if hit.clicked() {
			*settings = right;
		}
		let selected = *settings == right;
		hit.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, name));
		let hot = hit.hovered() || hit.has_focus();
		if selected {
			ui.painter().add(spectrum::lacquer(
				tab,
				11.,
				spectrum::colors().map(|c| mix(p.raised, c, 0.24)),
				1.,
				0.055,
			));
			ui.painter()
				.add(spectrum::rim(tab, 11., 1., spectrum::colors(), 0.72));
		} else if hot {
			ui.painter().rect_filled(tab, 11, p.raised);
		}
		let ink = if selected || hot {
			p.text_strong
		} else {
			p.muted
		};
		let text = ui.painter().layout_no_wrap(
			name.into(),
			FontId::new(13., design::semibold_family(ui.ctx())),
			ink,
		);
		let has_icon = text.size().x + 35. < width;
		let left = tab.center().x - (text.size().x + if has_icon { 22. } else { 0. }) * 0.5;
		if has_icon {
			icons::paint(
				ui.painter(),
				icon,
				Rect::from_center_size(pos2(left + 8., tab.center().y), vec2(16., 16.)),
				ink,
			);
		}
		ui.painter().galley(
			pos2(
				left + if has_icon { 22. } else { 0. },
				tab.center().y - text.size().y * 0.5,
			),
			text,
			ink,
		);
		hit.on_hover_cursor(egui::CursorIcon::PointingHand);
	}
}

fn action_button(ui: &mut Ui, icon: Icon, name: &str, color: C) -> bool {
	let p = design::palette(ui);
	let w = ui.available_width();
	let icon_w = if w < 130. { 32. } else { 41. };
	let text = ui.painter().layout(
		name.to_owned(),
		FontId::new(
			if w < 145. { 13. } else { 14. },
			design::semibold_family(ui.ctx()),
		),
		p.text_strong,
		(w - icon_w - 6.).max(20.),
	);
	let (r, hit) = ui.allocate_exact_size(vec2(w, (text.size().y + 13.).max(42.)), Sense::click());
	hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
	let hot = hit.hovered() || hit.has_focus();
	let tint = if ui.visuals().dark_mode {
		color
	} else {
		mix(color, C::BLACK, 0.5)
	};
	let ink = if hot {
		mix(p.raised, tint, 0.23)
	} else {
		mix(p.raised, tint, 0.09)
	};
	ui.painter().rect_filled(r, 14, ink);
	ui.painter().rect_stroke(
		r,
		14,
		(1., if hot { tint } else { mix(ink, tint, 0.25) }),
		StrokeKind::Inside,
	);
	icons::paint(
		ui.painter(),
		icon,
		Rect::from_center_size(r.left_center() + vec2(icon_w * 0.52, 0.), vec2(20., 20.)),
		tint,
	);
	ui.painter().galley(
		r.left_center() + vec2(icon_w, -text.size().y * 0.5),
		text,
		p.text_strong,
	);
	hit.on_hover_cursor(egui::CursorIcon::PointingHand)
		.clicked()
}

impl MessagingUi {
	/// The offline gallery uses the same waving animation as the live panel.
	pub fn preview_gesture(&mut self) {
		self.mio_open = true;
		self.studio_open = false;
		self.mio.settings = false;
		self.mio.was_open = false;
	}

	pub(super) fn mio_voice(&mut self) -> &mut Voice {
		&mut self.mio.voice
	}
	pub fn open_mio_settings(&mut self) {
		self.studio_open = false;
		self.mio_open = true;
		self.mio.settings = true;
	}

	pub(super) fn mio_config(&self) -> [u8; 5] {
		let mut v = self.mio_settings.unwrap_or(DEFAULT);
		for (x, max) in v.iter_mut().zip([2, 100, 8, 1, 1]) {
			*x = (*x).min(max)
		}
		v
	}

	pub(super) fn mio_button(&mut self, ui: &mut Ui, r: Rect) {
		let cfg = self.mio_config();
		if !ui.is_rect_visible(r) || !motion::visible_window(ui.ctx()) {
			return;
		}
		let icon = self.mio.dock.icon(ui, cfg[0], animated(cfg, ui.ctx()));
		let hit = ui.interact(r, ui.scope_id().with("mio-open"), Sense::click());
		hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Помощница Мио"));
		let p = design::palette(ui);
		let on = self.mio_open || hit.hovered() || hit.has_focus();
		let wide = r.width() > 72.;
		ui.painter()
			.rect_filled(r, 22, if on { p.selected } else { p.raised });
		ui.painter().add(spectrum::rim(
			r,
			20.,
			if on { 1.7 } else { 0.95 },
			spectrum::colors(),
			if on { 0.95 } else { 0.64 },
		));
		let center = if wide {
			r.left_center() + vec2(22., 0.)
		} else {
			r.center()
		};
		ui.painter().image(
			icon,
			Rect::from_center_size(center, vec2(37., 37.)),
			Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
			C::WHITE,
		);
		if wide {
			let label = self.mio.timer.map(clock).unwrap_or_else(|| "Мио".into());
			ui.painter().text(
				r.right_center() - vec2(29., 0.),
				Align2::CENTER_CENTER,
				label,
				FontId::new(
					if self.mio.timer.is_some() { 13. } else { 16. },
					design::semibold_family(ui.ctx()),
				),
				p.text_strong,
			);
		} else if self.mio.timer.is_some() {
			ui.painter().circle_filled(
				r.right_top() + vec2(-4., 5.),
				5.,
				C::from_rgb(35, 236, 163),
			);
		}
		if hit
			.on_hover_cursor(egui::CursorIcon::PointingHand)
			.on_hover_text("Помощница Мио   Ctrl + Alt + M")
			.clicked()
		{
			self.mio_open = !self.mio_open;
			self.studio_open = false;
		}
	}

	pub(super) fn mio_panel(&mut self, ui: &mut Ui, state: &State) {
		let ctx = ui.ctx().clone();
		if ctx.input_mut(|i| {
			i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::ALT, egui::Key::M)
		}) {
			self.mio_open = !self.mio_open;
			self.studio_open = false;
		}
		if let Some(end) = self.mio.timer {
			if Instant::now() >= end {
				self.mio.timer = None;
				self.mio.alert = true;
				self.mio.reply = "Время вышло! Можно немного отдохнуть.".into();
			} else {
				ctx.request_repaint_after(Duration::from_secs(1))
			}
		}
		if self.mio.alert {
			egui::Window::new("Мио  ·  Таймер")
				.anchor(Align2::CENTER_TOP, vec2(0., 82.))
				.collapsible(false)
				.resizable(false)
				.show(&ctx, |ui| {
					ui.label("Время вышло! Можно немного отдохнуть.");
					if ui.button("Готово").clicked() {
						self.mio.alert = false;
					}
				});
		}
		if self.mio_open {
			if !self.mio.was_open && animated(self.mio_config(), &ctx) {
				self.mio.react(Gesture::Wave);
			}
			if ui.available_width() >= 1120. && self.guild.is_none() && !self.nova_servers {
				egui::Panel::right("mio-assistant")
					.exact_size(358.)
					.show_separator_line(false)
					.frame(
						egui::Frame::new()
							.fill(design::palette(ui).sidebar)
							.inner_margin(16),
					)
					.show(ui, |ui| self.mio_contents(ui, state));
			} else {
				let modal = egui::Modal::new(egui::Id::unique("mio-modal")).show(&ctx, |ui| {
					ui.set_width((ctx.content_rect().width() - 40.).clamp(175., 350.));
					ui.set_height((ctx.content_rect().height() - 44.).clamp(140., 810.));
					self.mio_contents(ui, state);
				});
				if modal.should_close() {
					self.mio_open = false
				}
			}
		}
		if !self.mio_open && (self.mio.was_open || self.mio.portrait.is_some()) {
			if !self.reader.active() {
				self.mio.voice.stop();
			}
			self.mio.gesture = None;
			self.mio.gaze = egui::Vec2::ZERO;
			self.mio.portrait = None;
			self.mio.last_frame = None;
		}
		self.mio.was_open = self.mio_open;
	}

	fn stop_mio(&mut self) {
		self.reader.clear();
		self.mio.voice.stop();
	}

	fn mio_contents(&mut self, ui: &mut Ui, state: &State) {
		let p = design::palette(ui);
		let cfg = self.mio_config();
		let playing = self.mio.voice.speaking() || self.reader.active();
		if playing {
			// The sound can end while the portrait is scrolled out of view.
			ui.ctx().request_repaint_after(Duration::from_millis(140));
		}
		ui.spacing_mut().item_spacing = vec2(8., 7.);
		let compact = ui.available_width() < 263.;
		ui.horizontal(|ui| {
			ui.label(design::semibold(ui, "Мио", 23.));
			if !compact {
				ui.label(egui::RichText::new("Помощница").size(14.).color(p.muted));
			}
			ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
				if icons::button(ui, Icon::Close, 34., "Закрыть Мио").clicked() {
					self.mio_open = false;
				}
				let (icon, hint) = if self.mio.settings {
					(Icon::Bubble, "К командам")
				} else {
					(Icon::Sliders, "Образ и голос")
				};
				if icons::button(ui, icon, 34., hint).clicked() {
					self.mio.settings = !self.mio.settings;
				}
				if !playing
					&& ui.available_width() >= 34.
					&& icons::button(ui, Icon::Speaker, 34., "Озвучить ответ Мио").clicked()
				{
					if cfg[1] == 0 {
						self.mio.settings = true;
					} else {
						self.mio.say(cfg, ui.ctx(), !self.mio_neutral);
					}
				}
			});
		});
		if playing
			&& action_button(
				ui,
				Icon::Close,
				"Остановить речь",
				C::from_rgb(255, 131, 154),
			) {
			self.stop_mio();
		}
		let available = ui.available_height().max(40.);
		let reserve = if self.mio.settings { 480. } else { 395. };
		let height = (available - reserve).clamp(138., 310.);
		egui::ScrollArea::vertical()
			.id_salt(("mio", self.mio.settings))
			.auto_shrink([false, false])
			.max_height(available)
			.show(ui, |ui| {
				ui.set_width(ui.available_width());
				self.mio.hero(ui, cfg, height);
				tabs(ui, &mut self.mio.settings);
				if !self.mio.settings && !animated(cfg, ui.ctx())
					&& ui.link("Движение отключено · Настроить").clicked()
				{
					self.mio.settings = true;
				}
				if let Some(e) = self.mio.voice.error() {
					ui.add(
						egui::Label::new(egui::RichText::new(e).size(14.).color(p.text_strong))
							.wrap(),
					);
				}
				if self.mio.settings {
					self.mio_options(ui, state, cfg);
				} else if let Some(action) = self.mio_commands(ui, state, cfg) {
					self.mio_action(action, ui.ctx(), state);
				}
			});
	}

	fn mio_options(&mut self, ui: &mut Ui, state: &State, cfg: [u8; 5]) {
		let p = design::palette(ui);
		let mut v = cfg;
		if let Some(n) = design::segmented(ui, &SKINS, v[0] as usize) {
			v[0] = n as u8;
			if animated(cfg, ui.ctx()) {
				self.mio.react(Gesture::Wink);
			}
		}
		if motion::reduced(ui.ctx()) {
			self.motion_options(ui);
		}
		let mut animate = v[4] > 0;
		let reduced = motion::reduced(ui.ctx());
		ui.add_enabled_ui(!reduced, |ui| {
			design::switch(
				ui,
				"Движения Мио",
				Some(if reduced {
					"Включено ограничение движения"
				} else {
					"Жесты, мимика и взгляд за курсором"
				}),
				&mut animate,
			);
		});
		if animate && v[4] == 0 {
			self.mio.react(Gesture::Wave);
		}
		v[4] = u8::from(animate);
		if let Some(i) = design::segmented(
			ui,
			&["Мягкий голос", "Обычный голос"],
			usize::from(self.mio_neutral),
		) {
			self.mio_neutral = i == 1;
		}
		design::slider_row(ui, "Громкость", None, &mut v[1], 0..=100, "%");
		let mut rate = v[2] as i8 - 4;
		design::slider_row(ui, "Темп речи", None, &mut rate, -4..=4, "");
		v[2] = (rate + 4) as u8;
		let mut auto = v[3] > 0;
		design::switch(ui, "Озвучивать ответы Мио", None, &mut auto);
		v[3] = u8::from(auto);
		if v != cfg {
			if v[1] == 0 || (!auto && cfg[3] == 1 && !self.reader.active()) {
				self.stop_mio();
			}
			self.mio_settings = Some(v);
		}
		if crate::reader::is_dm(state) {
			self.reader_options(ui, state);
		}
		if !self.mio.voice.speaking()
			&& !self.reader.active()
			&& v[1] > 0
			&& action_button(
				ui,
				Icon::Speaker,
				"Озвучить ответ Мио",
				C::from_rgb(162, 186, 255),
			) {
			self.mio.say(v, ui.ctx(), !self.mio_neutral);
		}
		ui.add(
			egui::Label::new(
				egui::RichText::new("Мио использует русский голос Windows. Микрофон не нужен.")
					.size(13.5)
					.color(p.muted),
			)
			.wrap(),
		);
	}

	fn mio_commands(&mut self, ui: &mut Ui, state: &State, cfg: [u8; 5]) -> Option<Action> {
		let p = design::palette(ui);
		let mut action = None;
		let message = self.mio.message(animated(cfg, ui.ctx()));
		egui::Frame::new()
			.inner_margin(12)
			.corner_radius(egui::CornerRadius {
				nw: 4,
				ne: 17,
				sw: 17,
				se: 17,
			})
			.fill(mix(p.raised, p.accent, 0.095))
			.stroke((1., mix(p.raised, p.accent, 0.27)))
			.show(ui, |ui| {
				ui.set_width(ui.available_width());
				ui.add(
					egui::Label::new(egui::RichText::new(message).size(15.).color(p.text_strong))
						.wrap(),
				);
			});
		let narrow = ui.available_width() < 287.;
		if animated(cfg, ui.ctx()) {
			let gestures = [
				(Icon::Hand, "Помаши", Gesture::Wave),
				(Icon::Smile, "Подмигни", Gesture::Wink),
				(Icon::Sparkle, "Станцуй", Gesture::Dance),
			];
			ui.columns(3, |cols| {
				for (col, (icon, name, gesture)) in cols.iter_mut().zip(gestures) {
					let w = col.available_width();
					let (r, hit) = col.allocate_exact_size(vec2(w, 34.), Sense::click());
					hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
					let active = self.mio.gesture.is_some_and(|(g, _)| g == gesture);
					let tint = if active || hit.hovered() || hit.has_focus() {
						p.selected
					} else {
						p.raised
					};
					col.painter().rect_filled(r, 17, tint);
					if narrow {
						icons::paint(
							col.painter(),
							icon,
							Rect::from_center_size(r.center(), vec2(19., 19.)),
							p.text_strong,
						);
					} else {
						col.painter().text(
							r.center(),
							Align2::CENTER_CENTER,
							name,
							FontId::new(13., design::semibold_family(col.ctx())),
							p.text_strong,
						);
					}
					if hit
						.on_hover_cursor(egui::CursorIcon::PointingHand)
						.on_hover_text(name)
						.clicked()
					{
						action = Some(Action::React(gesture));
					}
				}
			});
		}
		egui::Frame::new()
			.fill(mix(p.base, p.raised, 0.44))
			.inner_margin(egui::Margin::symmetric(6, 3))
			.corner_radius(16)
			.stroke((1., mix(p.raised, p.accent, 0.32)))
			.show(ui, |ui| {
				ui.horizontal(|ui| {
					let hit = ui.add_sized(
						vec2((ui.available_width() - 52.).max(60.), 40.),
						egui::TextEdit::singleline(&mut self.mio.input)
							.frame(egui::Frame::NONE)
							.char_limit(90)
							.hint_text(if narrow {
								"Команда Мио"
							} else {
								"«Плиссе» или «Помощь»"
							}),
					);
					let send = icons::button(ui, Icon::Send, 40., "Выполнить команду").clicked();
					if send || (hit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
						action = Some(command(&std::mem::take(&mut self.mio.input)));
						hit.request_focus();
					}
				})
			});
		if crate::reader::is_dm(state) {
			if action_button(
				ui,
				Icon::Speaker,
				"Прочесть последнее",
				C::from_rgb(162, 186, 255),
			) {
				action = Some(Action::Read);
			}
		} else {
			ui.add(
				egui::Label::new(
					egui::RichText::new("Чтение доступно только в личном диалоге")
						.size(13.5)
						.color(p.muted),
				)
				.wrap(),
			);
		}
		let timer = self.mio.timer;
		let label = timer
			.map(|end| format!("Стоп {}", clock(end)))
			.unwrap_or_else(|| {
				if narrow {
					"25 мин".into()
				} else {
					"Фокус 25 мин".into()
				}
			});
		let buttons = [
			(
				Icon::Palette,
				if narrow {
					"Тема"
				} else {
					"Сменить вид"
				},
				C::from_rgb(201, 170, 255),
				Action::Next,
			),
			(
				Icon::Clock,
				label.as_str(),
				C::from_rgb(117, 230, 254),
				if timer.is_some() {
					Action::Cancel
				} else {
					Action::Focus(25)
				},
			),
			(
				Icon::Inbox,
				"Сводка",
				C::from_rgb(124, 239, 194),
				Action::Summary,
			),
			(
				Icon::Soundboard,
				"Саундпад",
				C::from_rgb(255, 184, 124),
				Action::Pad,
			),
		];
		let n = if ui.available_width() < 242. { 1 } else { 2 };
		for row in buttons.chunks(n) {
			ui.columns(n, |cols| {
				for (col, &(icon, name, tint, cmd)) in cols.iter_mut().zip(row) {
					if action_button(col, icon, name, tint) {
						action = Some(cmd);
					}
				}
			});
		}
		action
	}

	fn mio_action(&mut self, mut a: Action, ctx: &egui::Context, state: &State) {
		if a == Action::Next {
			a = Action::Look(next_look(scene::state()[0]));
		}
		self.stop_mio();
		let gesture = match a {
			Action::React(g) => g,
			Action::Welcome => Gesture::Wave,
			Action::Look(_) => Gesture::Wink,
			Action::Summary => Gesture::Smile,
			_ => Gesture::Nod,
		};
		let can_move = animated(self.mio_config(), ctx);
		if can_move {
			self.mio.react(gesture);
		}
		if a == Action::Read {
			if crate::reader::is_dm(state) {
				self.read_last_message(ctx, state);
			} else {
				self.mio.reply = "Чтение доступно только в личном диалоге".into();
			}
			ctx.request_repaint();
			return;
		}
		self.mio.reply=match a{
            Action::Welcome=>String::new(),
            Action::React(_) if !can_move=>"Сейчас движения отключены. Открой «Образ и голос» и включи анимации X-Cord и движения Мио.".into(),
            Action::React(g)=>match g {
                Gesture::Wave=>"Привет! Машу тебе рукой.",
                Gesture::Wink=>"Подмигнула! Хочешь, станцую?",
                Gesture::Nod=>"Киваю. Всё поняла!",
                Gesture::Smile=>"Улыбаюсь! Чем займёмся?",
                Gesture::Dance=>"Лови ритм! Можешь открыть саундпад и выбрать звук.",
            }.into(),
            Action::Look(n)=>{
                self.apply_collection(n,ctx);
                format!("Готово! Сейчас включено оформление «{}». Можно написать название другой темы.",NAMES[n as usize])
            },
            Action::Studio=>{
                self.mio_open=false;self.studio_tab=5;self.studio_open=true;
                "Открыла студию оформления.".into()
            },
            Action::Pad=>{
                self.mio_open=false;self.pad.open=true;
                "Саундпад открыт. Для проверки звука используй наушники.".into()
            },
            Action::Focus(min)=>{
                self.mio.timer=Some(Instant::now()+Duration::from_secs(min*60));self.mio.alert=false;
                format!("Таймер запущен на {min} мин. Панель можно закрыть. Я напомню о перерыве, пока открыт X-Cord.")
            },
            Action::Cancel=>if self.mio.timer.take().is_some(){"Таймер остановлен."}else{"Таймер не запущен."}.into(),
            Action::Summary=>{
                let unread=state.channels.iter().filter(|c|c.guild.is_none()&&state.unread(c.id)==Some(true)).count();
                let drafts=state.drafts.values().filter(|v|!v.is_empty()).count();
                format!("Личных чатов с новыми сообщениями — {unread}. Черновиков — {drafts}.")
            },
            Action::Voice=>{self.mio.settings=true;"Здесь можно выбрать мой образ, громкость и скорость речи.".into()},
            Action::Quiet=>{let mut v=self.mio_config();v[3]=0;self.mio_settings=Some(v);"Хорошо, буду отвечать текстом.".into()},
            _=>"Попробуй «Таймер 10 минут», «Отмени таймер», «Плиссе», «Сводка» или «Студия». Ещё я умею улыбаться, кивать, танцевать и подмигивать.".into()
        };
		let v = self.mio_config();
		if self.mio_open && v[3] > 0 {
			self.mio.say(v, ctx, !self.mio_neutral)
		}
		ctx.request_repaint();
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn commands_are_local_and_bounded() {
		for n in ORDER {
			assert_eq!(
				command(&format!("Включи {}", NAMES[n as usize])),
				Action::Look(n)
			);
		}
		for (s, a) in [
			("Поставь таймер 10 минут", Action::Focus(10)),
			("Фокус", Action::Focus(25)),
			("таймер 500", Action::Focus(120)),
			("стоп таймер", Action::Cancel),
			("Сводка", Action::Summary),
			("СТУДИЯ", Action::Studio),
			("саундпад", Action::Pad),
			("Не говори", Action::Quiet),
			("Мио, помаши!", Action::React(Gesture::Wave)),
			("Подмигни", Action::React(Gesture::Wink)),
			("Танцуй!", Action::React(Gesture::Dance)),
			("Кивни", Action::React(Gesture::Nod)),
			("Улыбнись", Action::React(Gesture::Smile)),
			("Прочти последнее", Action::Read),
			("?", Action::Help),
		] {
			assert_eq!(command(s), a)
		}
		assert_eq!(next_look(*ORDER.last().unwrap()), ORDER[0]);
	}
	#[test]
	fn panel_uses_both_layouts_and_commands_never_transmit() {
		let ctx = egui::Context::default();
		let state = test_support::demo_state();
		let mut m = MessagingUi::default();
		let drafts = state.drafts.clone();
		design::apply(&ctx);
		for (i, (w, h)) in [
			(290., 355.),
			(265., 440.),
			(375., 665.),
			(860., 665.),
			(1120., 665.),
			(1450., 860.),
		]
		.into_iter()
		.enumerate()
		{
			m.open_mio_settings();
			m.mio.settings = i % 2 == 0;
			// A new egui Area has an invisible sizing pass. Require the portrait
			// to be painted for every viewport after the modal has settled.
			m.mio.portrait = None;
			m.mio.last_frame = None;
			for _ in 0..4 {
				let _ = ctx.run_ui(
					egui::RawInput {
						screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h))),
						..Default::default()
					},
					|ui| m.mio_panel(ui, &state),
				);
			}
			assert!(
				m.mio_open && m.mio.portrait.is_some(),
				"missing portrait at {w}"
			);
		}
		m.mio_action(Action::Summary, &ctx, &state);
		assert!(m.mio.reply.contains("Черновиков"));
		m.mio_action(Action::Focus(5), &ctx, &state);
		assert!(m.mio.timer.is_some());
		m.mio_action(Action::Cancel, &ctx, &state);
		assert!(m.mio.timer.is_none());
		m.mio_action(Action::Pad, &ctx, &state);
		assert!(m.pad.open && !m.mio_open);
		assert!(!m.mio.voice.speaking());
		assert_eq!(drafts, state.drafts);
	}
	#[test]
	fn gestures_respect_reduced_motion_and_rotate_on_click() {
		let ctx = egui::Context::default();
		let state = test_support::demo_state();
		let mut m = MessagingUi::default();
		m.preview_gesture();
		assert!(m.mio_open && !m.mio.was_open);
		for g in [
			Gesture::Wink,
			Gesture::Wave,
			Gesture::Dance,
			Gesture::Smile,
			Gesture::Nod,
			Gesture::Wink,
		] {
			m.mio.tap();
			assert_eq!(m.mio.gesture.map(|(g, _)| g), Some(g));
		}
		m.mio.gesture = None;
		motion::set_reduced(&ctx, true);
		m.mio_action(Action::React(Gesture::Dance), &ctx, &state);
		assert!(m.mio.gesture.is_none());
		assert!(m.mio.reply.contains("отключены"));
		motion::set_reduced(&ctx, false);
		m.mio_settings = Some([0, 72, 4, 0, 0]);
		assert!(!animated(m.mio_config(), &ctx));
		m.mio_settings = None;
		m.mio_action(Action::React(Gesture::Wave), &ctx, &state);
		assert_eq!(m.mio.gesture.map(|(g, _)| g), Some(Gesture::Wave));
		assert!(!m.mio.voice.speaking());
	}
	#[test]
	fn malformed_prefs_are_safe() {
		let mut m = MessagingUi::default();
		m.mio_settings = Some([255; 5]);
		assert_eq!(m.mio_config(), [2, 100, 8, 1, 1]);
	}
}
