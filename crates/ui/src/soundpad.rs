use crate::{
	design,
	icons::{self, Icon},
};
#[derive(Clone, Copy)]
pub enum Action {
	Import(bool),
	Starter,
	Preview(usize),
	Send(usize),
	Remove(usize),
	Save(usize),
	UseCue(usize),
	Reset,
	Stop,
	Host,
	Join,
	Disconnect,
	Clear,
}
pub type Segment = [u16; 5];
#[derive(Default)]
pub struct Ink {
	pub target: Option<u64>,
	pub invitation: String,
	pub code: String,
	pub status: String,
	pub lines: Vec<Segment>,
	pub pending: Vec<Segment>,
	pub color: u16,
	pub pen: bool,
	last: Option<[u16; 2]>,
}
impl Ink {
	pub fn draw(&mut self, ui: &mut egui::Ui, rect: egui::Rect, target: u64) {
		if self.target != Some(target) || !rect.is_positive() {
			return;
		}
		let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
		let colors = [
			egui::Color32::from_rgb(89, 247, 218),
			egui::Color32::from_rgb(255, 111, 157),
			egui::Color32::YELLOW,
		];
		let point =
			|x: u16, y: u16| rect.min + rect.size() * egui::vec2(x as f32, y as f32) / 65535.;
		for &[x, y, u, v, c] in &self.lines {
			let pts = [point(x, y), point(u, v)];
			painter.line_segment(pts, (5., egui::Color32::BLACK.gamma_multiply(0.55)));
			painter.line_segment(pts, (3., colors[c as usize % 3]));
		}
		if !self.pen {
			return;
		}
		let pos = ui.input(|i| {
			i.pointer
				.interact_pos()
				.filter(|p| i.pointer.primary_down() && rect.contains(*p))
		});
		if let Some(p) = pos.filter(|_| ui.rect_contains_pointer(rect)) {
			let frac = (p - rect.min) / rect.size();
			let next = [(frac.x * 65535.) as u16, (frac.y * 65535.) as u16];
			if let Some([x, y]) = self.last.replace(next)
				&& next != [x, y]
				&& self.lines.len() < 4096
			{
				let seg = [x, y, next[0], next[1], self.color];
				self.lines.push(seg);
				self.pending.push(seg);
			}
		} else {
			self.last = None
		}
	}
}

use crate::design::mix;
use egui::{Align2, Color32 as C, FontId, Rect, Sense, Ui, Vec2, pos2, vec2};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct ClipInfo {
	pub title: String,
	pub favorite: bool,
	pub tint: u8,
	pub gain: u8,
	pub duration_ms: u32,
	pub peaks: Vec<u8>,
}
impl ClipInfo {
	pub fn new(index: usize) -> Self {
		Self {
			title: String::new(),
			favorite: false,
			tint: (index % 6) as u8,
			gain: 100,
			duration_ms: 0,
			peaks: Vec::new(),
		}
	}
}
#[derive(Clone, Copy)]
pub struct Playback {
	pub index: usize,
	pub elapsed_ms: u32,
	pub sent: bool,
}
struct Editor {
	index: usize,
	clip: ClipInfo,
	confirm: bool,
}

fn colors(ui: &Ui) -> [C; 6] {
	let bright = ui.ctx().theme() == egui::Theme::Light;
	let swatches = if bright {
		[0x6542bf, 0x007971, 0xad4c08, 0xb22c66, 0x2162bc, 0x447511]
	} else {
		[0xb095ff, 0x54ddcf, 0xffb16d, 0xff87ac, 0x77baff, 0xbbdf76]
	};
	swatches.map(|c| C::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8))
}
fn title<'a>(file: &'a str, clip: &'a ClipInfo) -> &'a str {
	if clip.title.trim().is_empty() {
		file.rsplit_once('.')
			.filter(|(s, _)| !s.is_empty())
			.map_or(file, |(s, _)| s)
	} else {
		clip.title.trim()
	}
}
fn seconds(ms: u32) -> String {
	if ms == 0 {
		"—".into()
	} else {
		format!("{:.1} с", ms.max(100) as f32 / 1000.).replace('.', ",")
	}
}

fn hit(ui: &Ui, rect: Rect, id: egui::Id, label: &str, enabled: bool) -> egui::Response {
	let enabled = enabled && ui.is_enabled();
	let r = ui.interact(
		rect,
		id,
		if enabled {
			Sense::click()
		} else {
			Sense::hover()
		},
	);
	r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
	let r = r.on_hover_text(label);
	if enabled {
		r.on_hover_cursor(egui::CursorIcon::PointingHand)
	} else {
		r
	}
}
fn caption(ui: &Ui, r: Rect, text: &str, size: f32, color: C) {
	let font = FontId::new(size, design::semibold_family(ui.ctx()));
	let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
	job.wrap.max_width = r.width().max(1.);
	job.wrap.max_rows = 1;
	job.wrap.break_anywhere = true;
	let galley = ui.painter().layout_job(job);
	let at = r.left_center() - vec2(0., galley.size().y * 0.5);
	ui.painter()
		.with_clip_rect(r.intersect(ui.clip_rect()))
		.galley(at, galley, color);
}
fn wave(ui: &Ui, rect: Rect, clip: &ClipInfo, tint: C, playing: Option<Playback>) {
	let count = clip.peaks.len().max(1);
	let step = rect.width() / count as f32;
	let p = design::palette(ui);
	if clip.peaks.is_empty() {
		ui.painter().text(
			rect.center(),
			Align2::CENTER_CENTER,
			"Нажмите «Себе» для анализа",
			FontId::proportional(11.),
			p.muted,
		);
		return;
	}
	let progress = playing.map(|s| s.elapsed_ms as f32 / clip.duration_ms.max(1) as f32);
	for (i, &peak) in clip.peaks.iter().enumerate() {
		let x = (i as f32 + 0.5) / count as f32;
		let h = 2. + (rect.height() - 2.) * (peak as f32 / 255.).sqrt();
		let col = match progress {
			Some(t) if x <= t => p.text_strong,
			Some(_) => mix(p.raised, tint, 0.5),
			None => tint,
		};
		let bar = Rect::from_center_size(
			pos2(rect.left() + rect.width() * x, rect.center().y),
			vec2((step * 0.65).clamp(1., 4.), h),
		);
		ui.painter().rect_filled(bar, 2, col);
	}
}
#[derive(Default)]
pub struct Pad {
	pub open: bool,
	pub files: Vec<String>,
	pub info: Vec<ClipInfo>,
	pub playing: Option<Playback>,
	pub cue: Option<String>,
	pub action: Option<Action>,
	pub volume: u8,
	pub status: String,
	pub busy: bool,
	pub ink: std::cell::RefCell<Ink>,
	search: String,
	favorites: bool,
	editor: Option<Editor>,
	demo_time: Option<f64>,
}
impl Pad {
	fn filtered(&self) -> Vec<usize> {
		let term = self.search.trim().to_lowercase();
		self.files
			.iter()
			.zip(&self.info)
			.enumerate()
			.filter(|(_, (file, clip))| {
				(!self.favorites || clip.favorite)
					&& (term.is_empty()
						|| file.to_lowercase().contains(&term)
						|| clip.title.to_lowercase().contains(&term))
			})
			.map(|(i, _)| i)
			.collect()
	}
	pub fn reveal_import(&mut self) {
		self.search.clear();
		self.favorites = false;
		self.editor = None;
	}
	/// Offline fixture for the desktop preview. No device or network access.
	pub fn demo(&mut self, ctx: &egui::Context) {
		let now = ctx.input(|i| i.time);
		if self.demo_time.is_none() {
			self.volume = 70;
			for (i, file) in [
				"Аплодисменты.wav",
				"Капля.ogg",
				"Фанфары.mp3",
				"Удивление.wav",
				"Космос.flac",
				"Барабаны.mp3",
			]
			.iter()
			.enumerate()
			{
				self.files.push(file.to_string());
				let mut clip = ClipInfo::new(i);
				clip.favorite = matches!(i, 0 | 3);
				clip.duration_ms = [3200, 900, 4500, 1700, 7400, 2800][i];
				clip.peaks = (0..48)
					.map(|j| {
						let x = (j + i * 48) as f32;
						let env = (x * 0.18 * (i + 1) as f32).sin().abs();
						(7. + env * (115. + 110. * (x * 7.7).sin())) as u8
					})
					.collect();
				self.info.push(clip);
			}
			self.demo_time = Some(now);
		}
		if let Some(action) = self.action.take() {
			match action {
				Action::Preview(i) | Action::Send(i) if i < self.files.len() => {
					self.playing = Some(Playback {
						index: i,
						elapsed_ms: 0,
						sent: matches!(action, Action::Send(_)),
					});
					self.demo_time = Some(now);
				}
				Action::Stop => self.playing = None,
				Action::Remove(i) if i < self.files.len() => {
					self.playing = None;
					self.info.remove(i);
					self.files.remove(i);
				}
				Action::Starter => self.status = "В деморежиме доступны шесть примеров".into(),
				Action::Save(_) => {}
				_ => self.status = "Демонстрация интерфейса без доступа к файлам и звонку".into(),
			}
		}
		if let Some(s) = &mut self.playing {
			s.elapsed_ms = ((now - self.demo_time.unwrap_or(now)) * 1000.) as u32;
			if s.elapsed_ms >= self.info[s.index].duration_ms {
				self.playing = None;
			}
		}
		self.show(ctx, true, false, false)
	}

	fn tile(&mut self, ui: &mut Ui, r: Rect, i: usize, live: bool) {
		if !ui.is_rect_visible(r) {
			return;
		}
		let p = design::palette(ui);
		let id = ui.scope_id().with(("sample", i));
		let clip = &self.info[i];
		let name = title(&self.files[i], clip);
		let palette = colors(ui);
		let tint = palette[clip.tint as usize % palette.len()];
		let playing = self.playing.filter(|s| s.index == i);
		let over = ui.rect_contains_pointer(r);
		let strength = if playing.is_some() {
			0.31
		} else if over {
			0.22
		} else {
			0.14
		};
		let paint = ui.painter().clone();
		paint.add(crate::spectrum::lacquer(
			r,
			18.,
			[
				mix(p.raised, tint, strength),
				mix(p.chat, tint, 0.12),
				mix(p.raised, tint, 0.06),
				mix(p.raised, tint, strength),
			],
			1.,
			0.,
		));
		paint.rect_stroke(
			r,
			18,
			(
				1.,
				if playing.is_some() {
					tint
				} else {
					mix(p.border, tint, if over { 0.55 } else { 0.25 })
				},
			),
			egui::StrokeKind::Inside,
		);
		let top = r.min + vec2(14., 23.);
		let name_rect = Rect::from_min_size(top - vec2(0., 15.), vec2(r.width() - 86., 30.));
		caption(ui, name_rect, name, 15., p.text_strong);
		let edit_rect = Rect::from_center_size(pos2(r.right() - 23., top.y), Vec2::splat(30.));
		let fav_rect = edit_rect.translate(vec2(-32., 0.));
		let edit = hit(ui, edit_rect, id.with("edit"), "Настроить звук", !self.busy);
		let fav = hit(
			ui,
			fav_rect,
			id.with("star"),
			if clip.favorite {
				"Убрать из избранного"
			} else {
				"В избранное"
			},
			!self.busy,
		);
		for (resp, icon, col) in [
			(&edit, Icon::Pencil, p.text),
			(
				&fav,
				if clip.favorite {
					Icon::StarFill
				} else {
					Icon::Star
				},
				if clip.favorite { tint } else { p.text },
			),
		] {
			if resp.hovered() || resp.has_focus() {
				paint.rect_filled(resp.rect, 10, mix(p.raised, tint, 0.25));
			}
			icons::paint(&paint, icon, resp.rect.shrink(6.), col);
		}
		ui.interact(name_rect, id.with("title"), Sense::hover())
			.on_hover_text(&self.files[i]);
		let middle = r.min + vec2(14., 63.);
		wave(
			ui,
			Rect::from_min_size(middle - vec2(0., 16.), vec2(r.width() - 82., 32.)),
			clip,
			tint,
			playing,
		);
		paint.text(
			pos2(r.right() - 14., middle.y),
			Align2::RIGHT_CENTER,
			seconds(clip.duration_ms),
			FontId::proportional(13.),
			p.text,
		);
		let button_width = (r.width() - 32.) / 2.;
		for send in [false, true] {
			let at = r.left_bottom() + vec2(12. + if send { button_width + 8. } else { 0. }, -46.);
			let rect = Rect::from_min_size(at, vec2(button_width, 34.));
			let allow = !self.busy && self.volume > 0 && clip.gain > 0 && (!send || live);
			let tip = if send && !live {
				"Подключитесь к звонку и включите микрофон"
			} else if self.busy {
				"Идёт загрузка"
			} else if !allow {
				"Увеличьте громкость"
			} else if send {
				"Передать участникам звонка"
			} else {
				"Послушать только на этом устройстве"
			};
			let response = hit(ui, rect, id.with(send), tip, allow);
			let active = allow && (response.hovered() || response.has_focus());
			let (fill, fg) = if !allow {
				(mix(p.chat, p.raised, 0.5), p.muted)
			} else if send {
				(
					if active {
						mix(tint, p.text_strong, 0.2)
					} else {
						tint
					},
					if ui.ctx().theme() == egui::Theme::Dark {
						C::from_rgb(18, 19, 32)
					} else {
						C::WHITE
					},
				)
			} else {
				(
					mix(p.chat, tint, if active { 0.3 } else { 0.10 }),
					p.text_strong,
				)
			};
			paint.rect_filled(rect, 11, fill);
			if !send || !allow {
				paint.rect_stroke(
					rect,
					11,
					(1., mix(p.border, tint, 0.25)),
					egui::StrokeKind::Inside,
				);
			}
			let font = FontId::new(13., design::semibold_family(ui.ctx()));
			let text = if send { "В звонок" } else { "Себе" };
			let label = paint.layout_no_wrap(text.into(), font, fg);
			let center = rect.center();
			let show_icon = button_width >= label.size().x + 31.;
			let gap = if show_icon { 11. } else { 0. };
			if show_icon {
				icons::paint(
					&paint,
					if send { Icon::Phone } else { Icon::Headphones },
					Rect::from_center_size(
						center - vec2(3. + label.size().x / 2., 0.),
						Vec2::splat(16.),
					),
					fg,
				);
			}
			paint.galley(center + vec2(gap, 0.) - label.size() / 2., label, fg);
			if allow && response.clicked() {
				self.action = Some(if send {
					Action::Send(i)
				} else {
					Action::Preview(i)
				});
			}
		}
		if !self.busy && edit.clicked() {
			self.editor = Some(Editor {
				index: i,
				clip: clip.clone(),
				confirm: false,
			});
		}
		if !self.busy && fav.clicked() {
			self.info[i].favorite = !self.info[i].favorite;
			self.action = Some(Action::Save(i));
		}
	}
	pub fn notifications(&mut self, ui: &mut egui::Ui) {
		ui.heading("Звук сообщений");
		ui.label(self.cue.as_deref().unwrap_or("Стандартный звук"));
		ui.horizontal_wrapped(|ui| {
			if design::primary_button(ui, "Выбрать файл").clicked() {
				self.action = Some(Action::Import(true))
			}
			if self.cue.is_some() {
				if design::secondary_button(ui, "Прослушать").clicked() {
					self.action = Some(Action::Preview(usize::MAX))
				}
				if design::secondary_button(ui, "Сбросить").clicked() {
					self.action = Some(Action::Reset)
				}
			}
		});
		ui.weak("До 6 секунд · MP3, WAV, FLAC, OGG · до 12 МБ");
		if !self.status.is_empty() {
			ui.label(&self.status);
		}
		ui.add_space(12.);
	}

	fn edit(&mut self, ui: &mut Ui) {
		let Some(draft) = self.editor.as_mut() else {
			return;
		};
		let i = draft.index;
		let Some(file) = self.files.get(i) else {
			self.editor = None;
			return;
		};
		let p = design::palette(ui);
		let mut close = false;
		ui.horizontal(|ui| {
			if icons::button(ui, Icon::ArrowLeft, 34., "Назад без сохранения").clicked()
			{
				close = true;
			}
			ui.label(design::semibold(ui, "Настроить звук", 18.).color(p.text_strong));
		});
		ui.add(egui::Label::new(egui::RichText::new(file).color(p.muted)).truncate())
			.on_hover_text(file);
		ui.add(
			egui::TextEdit::singleline(&mut draft.clip.title)
				.hint_text("Своё название")
				.char_limit(64)
				.desired_width(f32::INFINITY)
				.margin(10.),
		);
		ui.label("Цвет карточки");
		ui.horizontal_wrapped(|ui| {
			for (n, tint) in colors(ui).into_iter().enumerate() {
				let (r, response) = ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
				let label = ["Сирень", "Мята", "Янтарь", "Роза", "Небо", "Лайм"][n];
				response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
				if response
					.on_hover_cursor(egui::CursorIcon::PointingHand)
					.on_hover_text(label)
					.clicked()
				{
					draft.clip.tint = n as u8;
				}
				ui.painter().circle_filled(r.center(), 11., tint);
				if n == draft.clip.tint as usize {
					ui.painter()
						.circle_stroke(r.center(), 14., (1.5, p.text_strong));
				}
			}
		});
		design::slider_row(
			ui,
			"Громкость звука",
			Some("Применяется вместе с общей громкостью при запуске."),
			&mut draft.clip.gain,
			0..=100,
			"%",
		);
		ui.horizontal_wrapped(|ui| {
			if design::primary_button(ui, "Сохранить").clicked() {
				draft.clip.title = draft.clip.title.trim().to_owned();
				self.info[i] = draft.clip.clone();
				self.action = Some(Action::Save(i));
				close = true;
			}
			if design::secondary_button(ui, "Отмена").clicked() {
				close = true;
			}
		});
		ui.separator();
		ui.weak("Для уведомлений используется исходный файл длительностью до 6 секунд.");
		ui.horizontal_wrapped(|ui| {
			if ui
				.add_enabled(
					!self.busy && draft.clip.duration_ms <= 6000,
					egui::Button::new("Сделать звуком сообщений")
						.min_size(vec2(0., 34.))
						.corner_radius(10),
				)
				.clicked()
			{
				self.action = Some(Action::UseCue(i));
				close = true;
			}
			if !draft.confirm && design::secondary_button(ui, "Убрать из списка").clicked()
			{
				draft.confirm = true;
			}
		});
		if draft.confirm {
			ui.label("Убрать звук из саундпада? Файл на диске останется.");
			ui.horizontal_wrapped(|ui| {
				if design::secondary_button(ui, "Оставить").clicked() {
					draft.confirm = false;
				}
				if ui
					.button(egui::RichText::new("Убрать").color(p.danger))
					.clicked()
				{
					self.action = Some(Action::Remove(i));
					close = true;
				}
			});
		}
		if close {
			self.editor = None;
		}
	}

	fn header(&mut self, ui: &mut Ui, live: bool) {
		let p = design::palette(ui);
		let width = ui.available_width();
		let wide = width >= 440.;
		let (r, _) = ui.allocate_exact_size(vec2(width, 54.), Sense::hover());
		let mark = Rect::from_center_size(r.left_center() + vec2(23., 0.), Vec2::splat(46.));
		let c = colors(ui);
		ui.painter().add(crate::spectrum::lacquer(
			mark,
			15.,
			[c[0], c[4], c[1], c[0]],
			1.,
			0.08,
		));
		icons::paint(
			ui.painter(),
			Icon::Soundboard,
			mark.shrink(10.),
			if ui.ctx().theme() == egui::Theme::Light {
				C::WHITE
			} else {
				p.chat
			},
		);
		let close = Rect::from_center_size(r.right_center() - vec2(18., 0.), Vec2::splat(36.));
		let add = Rect::from_min_size(
			pos2(close.left() - if wide { 151. } else { 46. }, close.top()),
			vec2(if wide { 141. } else { 36. }, 36.),
		);
		let can_add = !self.files.is_empty() && self.editor.is_none() && width >= 335.;
		let pack_width = if width >= 625. { 140. } else { 36. };
		let pack = Rect::from_min_size(
			pos2(add.left() - pack_width - 10., add.top()),
			vec2(pack_width, 36.),
		);
		if can_add {
			let resp = hit(
				ui,
				pack,
				ui.scope_id().with("pack"),
				"Добавить шесть эффектов X-Cord в коллекцию",
				!self.busy,
			);
			ui.painter().rect_filled(
				pack,
				12,
				if resp.hovered() || resp.has_focus() {
					p.hover
				} else {
					p.raised
				},
			);
			ui.painter()
				.rect_stroke(pack, 12, (1., p.border), egui::StrokeKind::Inside);
			icons::paint(
				ui.painter(),
				Icon::Sparkle,
				Rect::from_center_size(pack.left_center() + vec2(18., 0.), Vec2::splat(18.)),
				c[0],
			);
			if pack_width > 36. {
				caption(
					ui,
					pack.with_min_x(pack.left() + 33.),
					"Набор X-Cord",
					13.,
					p.text_strong,
				);
			}
			if !self.busy && resp.clicked() {
				self.action = Some(Action::Starter);
			}
		}
		let tr = Rect::from_min_size(
			r.min + vec2(58., 1.),
			vec2(
				if can_add { pack.left() } else { add.left() } - r.left() - 61.,
				29.,
			),
		);
		caption(
			ui,
			tr,
			"Саундпад",
			if wide { 23. } else { 18. },
			p.text_strong,
		);
		let mode = if self.demo_time.is_some() {
			"Деморежим"
		} else if live {
			"В звонке"
		} else {
			"Только себе"
		};
		let dot = pos2(tr.left() + 4., r.bottom() - 13.);
		ui.painter()
			.circle_filled(dot, 3.5, if live { p.positive } else { p.muted });
		ui.painter().text(
			dot + vec2(10., 0.),
			Align2::LEFT_CENTER,
			mode,
			FontId::proportional(12.),
			p.text,
		);
		let x = hit(ui, close, ui.scope_id().with("close"), "Закрыть", true);
		ui.painter().rect_filled(
			close,
			12,
			if x.hovered() || x.has_focus() {
				p.hover
			} else {
				p.raised
			},
		);
		icons::paint(ui.painter(), Icon::Close, close.shrink(8.), p.text_strong);
		if x.clicked() {
			self.open = false;
		}
		if self.editor.is_none() {
			let import = hit(
				ui,
				add,
				ui.scope_id().with("import"),
				"Добавить звук  ·  MP3, WAV, FLAC, OGG  ·  до 30 с и 12 МБ",
				!self.busy,
			);
			ui.painter().rect_filled(
				add,
				12,
				if self.busy {
					p.raised
				} else if import.hovered() || import.has_focus() {
					mix(p.accent, p.accent_text, 0.12)
				} else {
					p.accent
				},
			);
			let fg = if self.busy { p.muted } else { p.accent_text };
			icons::paint(
				ui.painter(),
				Icon::Plus,
				Rect::from_center_size(add.left_center() + vec2(18., 0.), Vec2::splat(18.)),
				fg,
			);
			if wide {
				caption(
					ui,
					add.with_min_x(add.left() + 33.),
					"Добавить звук",
					13.,
					fg,
				);
			}
			if !self.busy && import.clicked() {
				self.action = Some(Action::Import(false));
			}
		}
	}

	fn transport(&mut self, ui: &mut Ui) {
		let p = design::palette(ui);
		let width = ui.available_width();
		let narrow = width < 500.;
		let (r, _) =
			ui.allocate_exact_size(vec2(width, if narrow { 88. } else { 62. }), Sense::hover());
		ui.painter().rect_filled(r, 16, p.raised);
		let right = r.right() - 12.;
		let stop = Rect::from_min_size(
			pos2(right - 84., r.top() + if narrow { 8. } else { 13. }),
			vec2(84., 36.),
		);
		let vol = if narrow {
			Rect::from_min_size(r.left_bottom() + vec2(14., -36.), vec2(width - 28., 28.))
		} else {
			Rect::from_min_size(
				pos2(stop.left() - width * 0.39 - 16., r.center().y - 14.),
				vec2(width * 0.39, 28.),
			)
		};
		let mut child = ui.new_child(
			egui::UiBuilder::new()
				.max_rect(vol)
				.layout(egui::Layout::top_down(egui::Align::Min)),
		);
		let slider = design::slider(&mut child, &mut self.volume, 0..=100, "%");
		slider.on_hover_text("Общая громкость для следующего запуска");
		let text = Rect::from_min_max(
			r.min + vec2(14., 5.),
			pos2(
				if narrow { stop.left() } else { vol.left() } - 8.,
				stop.bottom() + 5.,
			),
		);
		let (top, detail) = if let Some(s) = self.playing {
			let name = self
				.files
				.get(s.index)
				.zip(self.info.get(s.index))
				.map(|(f, c)| title(f, c))
				.unwrap_or("Звук сообщений");
			let mode = if s.sent {
				"В звонок"
			} else {
				"Только себе"
			};
			(name, format!("{mode}  ·  {}", seconds(s.elapsed_ms)))
		} else if self.busy {
			("Загрузка…", "Проверяем аудиофайл".into())
		} else {
			(
				"Громкость",
				if self.volume == 0 {
					"Звук выключен".into()
				} else {
					"Для всех звуков".into()
				},
			)
		};
		caption(ui, text.translate(vec2(0., -9.)), top, 14., p.text_strong);
		caption(ui, text.translate(vec2(0., 10.)), &detail, 12., p.muted);
		let enabled = self.playing.is_some() || self.busy;
		let button = hit(
			ui,
			stop,
			ui.scope_id().with("stop"),
			"Остановить звук",
			enabled,
		);
		let fg = if enabled { p.text_strong } else { p.muted };
		ui.painter().rect_filled(
			stop,
			11,
			if enabled {
				mix(
					p.chat,
					p.danger,
					if button.hovered() || button.has_focus() {
						0.55
					} else {
						0.3
					},
				)
			} else {
				p.chat
			},
		);
		ui.painter().rect_filled(
			Rect::from_center_size(stop.left_center() + vec2(18., 0.), Vec2::splat(11.)),
			2,
			if enabled { p.danger } else { fg },
		);
		caption(ui, stop.with_min_x(stop.left() + 32.), "Стоп", 13., fg);
		if enabled && button.clicked() {
			self.action = Some(Action::Stop);
		}
	}

	pub fn show(&mut self, ctx: &egui::Context, live: bool, sharing: bool, watching: bool) {
		if !self.open {
			return;
		}
		if self.playing.is_some() {
			ctx.request_repaint_after(Duration::from_millis(if crate::motion::reduced(ctx) {
				150
			} else {
				40
			}));
		}
		let p = design::palette_for(ctx);
		let area = ctx.content_rect();
		let padding = if area.width() > 550. { 20 } else { 12 };
		let width = (area.width() - 2. * padding as f32 - 28.).clamp(265., 808.);
		let available = (area.height() - 2. * padding as f32 - 36.).max(230.);
		let modal = egui::Modal::new(egui::Id::unique("xcord-pad"))
			.backdrop_color(crate::dialog::backdrop(ctx))
			.frame(
				egui::Frame::new()
					.fill(p.chat)
					.inner_margin(padding)
					.corner_radius(24)
					.stroke((1., p.border)),
			)
			.show(ctx, |ui| {
				ui.set_width(width);
				// The default egui Area has a 400-point initial height. Give the
				// scroller the actual viewport budget before measuring the library.
				ui.set_max_height(available);
				ui.spacing_mut().item_spacing = vec2(8., 10.);
				let top = ui.cursor().min.y;
				self.header(ui, live);
				self.transport(ui);
				let height = (available - (ui.cursor().min.y - top)).max(80.);
				egui::ScrollArea::vertical()
					.id_salt(("sound-library", self.editor.is_some()))
					.max_height(height)
					.auto_shrink([false, true])
					.show(ui, |ui| {
						if !self.status.is_empty() {
							ui.colored_label(p.text, &self.status);
						}
						if self.editor.is_some() {
							self.edit(ui);
							return;
						}
						if self.files.is_empty() {
							ui.add_space(12.);
							ui.vertical_centered(|ui| {
								ui.label(
									design::semibold(ui, "Соберите свою коллекцию", 18.)
										.color(p.text_strong),
								);
								ui.label(
									"Добавьте файл через «+» или начните с шести эффектов X-Cord.",
								);
								if ui
									.add_enabled(
										!self.busy,
										egui::Button::new(
											egui::RichText::new("Добавить набор X-Cord")
												.color(p.accent_text),
										)
										.fill(p.accent)
										.min_size(vec2(202., 38.))
										.corner_radius(12),
									)
									.clicked()
								{
									self.action = Some(Action::Starter);
								}
								ui.weak("MP3, WAV, FLAC, OGG  ·  до 30 с и 12 МБ");
								ui.weak(
									"«Себе» — для проверки. «В звонок» — для участников разговора.",
								);
							});
							ui.add_space(12.);
						} else {
							let w = ui.available_width();
							ui.horizontal_wrapped(|ui| {
								let tabs = [
									format!("Все  {}", self.files.len()),
									format!(
										"Избранное  {}",
										self.info.iter().filter(|c| c.favorite).count()
									),
								];
								if let Some(selected) = design::segmented(
									ui,
									&[&tabs[0], &tabs[1]],
									self.favorites as usize,
								) {
									self.favorites = selected == 1;
								}
								let search_width = if w < 470. {
									w - 4.
								} else {
									(w - 252.).clamp(170., 460.)
								};
								ui.add_sized(
									[search_width, 34.],
									egui::TextEdit::singleline(&mut self.search)
										.hint_text("Найти звук")
										.char_limit(96)
										.margin(8.),
								);
							});
							let ids = self.filtered();
							if ids.is_empty() {
								ui.add_space(10.);
								ui.label(if self.search.trim().is_empty() {
									"Нажмите звезду на карточке звука, чтобы добавить его сюда."
								} else {
									"По запросу ничего не нашлось."
								});
								if design::secondary_button(ui, "Показать все звуки").clicked()
								{
									self.reveal_import();
								}
							}
							let cols = if w >= 710. {
								3
							} else if w >= 470. {
								2
							} else {
								1
							};
							let gap = 12.;
							let item = (w - gap * (cols - 1) as f32) / cols as f32;
							for row in ids.chunks(cols) {
								let (line, _) =
									ui.allocate_exact_size(vec2(w, 142.), Sense::hover());
								for (col, &i) in row.iter().enumerate() {
									let r = Rect::from_min_size(
										line.min + vec2((item + gap) * col as f32, 0.),
										vec2(item, line.height()),
									);
									self.tile(ui, r, i, live);
								}
							}
							if !live {
								ui.weak(
									"Чтобы передать звук, подключитесь к звонку и включите микрофон.",
								);
							}
						}
						ui.separator();
						self.drawing(ui, sharing, watching);
					});
			});
		if modal.should_close() {
			self.open = false;
		}
		if !self.open {
			self.editor = None;
		}
	}
	fn drawing(&mut self, ui: &mut Ui, sharing: bool, watching: bool) {
		let ctx = ui.ctx().clone();
		ui.collapsing(
			"Рисование на демонстрации · локальная сеть",
			|ui| {
				let ink = self.ink.get_mut();
				if ink.target.is_none() {
					ui.weak(
						"Одна сеть или VPN. Ведущий показывает экран, зритель смотрит одну трансляцию.",
					);
					if ui
						.add_enabled(sharing, egui::Button::new("Разрешить рисование"))
						.clicked()
					{
						self.action = Some(Action::Host)
					}
					ui.add(
						egui::TextEdit::singleline(&mut ink.code)
							.hint_text("Код ведущего")
							.char_limit(128),
					);
					if ui
						.add_enabled(watching, egui::Button::new("Подключиться"))
						.clicked()
					{
						self.action = Some(Action::Join)
					}
				} else {
					if !ink.invitation.is_empty()
						&& ui.button("Скопировать код для друга").clicked()
					{
						ctx.copy_text(ink.invitation.clone());
					}
					ui.checkbox(&mut ink.pen, "Рисовать мышью по видео");
					ui.horizontal_wrapped(|ui| {
						for (i, s) in ["Мята", "Роза", "Лимон"].iter().enumerate() {
							ui.selectable_value(&mut ink.color, i as u16, *s);
						}
						if ui.button("Очистить").clicked() {
							self.action = Some(Action::Clear)
						}
						if ui.button("Отключить").clicked() {
							self.action = Some(Action::Disconnect)
						}
					});
				}
				ui.label(&ink.status);
			},
		);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn demo_renders_at_different_widths_without_dispatching_audio() {
		let ctx = egui::Context::default();
		let mut pad = Pad::default();
		pad.open = true;
		for width in [340., 600., 1200.] {
			let _ = ctx.run_ui(
				egui::RawInput {
					screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 625.))),
					..Default::default()
				},
				|ui| pad.demo(ui.ctx()),
			);
			assert_eq!(pad.filtered().len(), 6);
			assert!(pad.action.is_none());
			assert!(pad.playing.is_none());
		}
	}
	#[test]
	fn search_keeps_original_index_and_matches_labels_and_files() {
		let mut pad = Pad::default();
		pad.files = vec!["one.wav".into(), "two.mp3".into()];
		pad.info = vec![ClipInfo::new(0), ClipInfo::new(1)];
		pad.info[1].title = "Капля".into();
		pad.info[1].favorite = true;
		pad.favorites = true;
		pad.search = "  КАП ".into();
		assert_eq!(pad.filtered(), [1]);
		pad.search = "TWO".into();
		assert_eq!(pad.filtered(), [1]);
		pad.search = "one".into();
		assert!(pad.filtered().is_empty());
		pad.reveal_import();
		assert_eq!(pad.filtered(), [0, 1]);
		assert_eq!(title("one.wav", &pad.info[0]), "one");
	}
}
