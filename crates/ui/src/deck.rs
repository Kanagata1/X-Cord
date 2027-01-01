//! Navigation, chat layouts and local interaction preferences.
use super::{
	Command, Id, MessagingUi, State,
	design::{self, mix},
	fluid,
	icons::{self, Icon},
	motion, scene, spectrum,
};
use egui::{Align2, Color32 as C, FontId, Rect, Sense, Shape, StrokeKind, Ui, pos2, vec2};
use std::cell::Cell;
// Layout, buttons, specular strength, custom glyphs, intro, jump strip,
// message material, animated selection.
type Options = [u8; 8];
const ORBIT: Options = [1, 2, 42, 1, 1, 0, 1, 1];
const FLOW: Options = [2, 2, 47, 1, 1, 0, 2, 1];
const TABS: Options = [3, 1, 60, 1, 1, 0, 2, 1];
const JOURNAL: Options = [4, 2, 28, 1, 1, 0, 3, 1];
const CLASSIC: Options = [0, 0, 0, 0, 0, 0, 0, 0];
thread_local! {static ACTIVE:Cell<Options>=const{Cell::new(CLASSIC)};}
fn normalize(mut v: Options) -> Options {
	for (x, max) in v.iter_mut().zip([4, 2, 100, 1, 1, 1, 3, 1]) {
		*x = (*x).min(max)
	}
	v
}
pub(super) fn defaults() -> Options {
	ORBIT
}
pub(super) fn sync(value: Option<Options>) {
	let v = normalize(value.unwrap_or(ORBIT));
	ACTIVE.set(v);
	fluid::sync(v[1], v[2], v[3] != 0);
}
pub(super) fn mode() -> u8 {
	ACTIVE.get()[0]
}
pub(super) fn side(ui: &Ui) -> bool {
	mode() == 1 && ui.available_width() >= 970. && ui.available_height() >= 453.
}
fn font(ui: &Ui, px: f32) -> FontId {
	FontId::new(px, design::semibold_family(ui.ctx()))
}
fn paint_icon(ui: &Ui, r: Rect, icon: Icon, c: C) {
	icons::paint(ui.painter(), icon, r, c)
}
fn icon_button(
	ui: &mut Ui,
	r: Rect,
	id: usize,
	icon: Icon,
	title: &str,
	active: bool,
	labels: bool,
) -> bool {
	let p = design::palette(ui);
	let press = ui.interact(r, ui.scope_id().with(("orbit-tools", id)), Sense::click());
	press.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, title));
	let hot = press.hovered() || press.has_focus();
	let hover =
		ui.ctx()
			.animate_bool_with_time(press.id.with("lift"), hot, motion::time(ui.ctx(), 0.18));
	let tone = mix(p.accent, scene::tone(), 0.28);
	let ink = if active || hot {
		p.text_strong
	} else {
		mix(p.muted, p.text_strong, 0.52)
	};
	let center = r.center() - vec2(0., if labels { 9. } else { 0. });
	let rect = Rect::from_center_size(center - vec2(0., hover * 1.5), vec2(48., 38.));
	let dark = ui.visuals().dark_mode;
	if active || hover > 0. {
		let bg = if active {
			mix(p.sidebar, tone, if dark { 0.38 } else { 0.19 })
		} else {
			p.hover.gamma_multiply(hover)
		};
		ui.painter().rect_filled(rect, 13, bg);
		if active || press.has_focus() {
			ui.painter().rect_stroke(
				rect,
				13,
				(
					1.,
					if press.has_focus() {
						p.text_strong
					} else {
						mix(bg, tone, 0.46)
					},
				),
				StrokeKind::Inside,
			);
		}
	}
	paint_icon(
		ui,
		fluid::glyph_rect(
			&press,
			Rect::from_center_size(rect.center(), vec2(24., 24.)),
		),
		icon,
		ink,
	);
	if labels {
		ui.painter().text(
			r.center_bottom() - vec2(0., 8.),
			Align2::CENTER_CENTER,
			title,
			font(ui, 12.),
			ink,
		);
	}
	press
		.on_hover_cursor(egui::CursorIcon::PointingHand)
		.on_hover_text(title)
		.clicked()
}

/// Session only. Never pull unopened, blocked or requested DMs into the tab strip.
#[derive(Default)]
pub(super) struct OpenTabs {
	owner: Option<Id>,
	ids: Vec<Id>,
}
impl OpenTabs {
	fn update(&mut self, state: &State) -> bool {
		let owner = state.user.as_ref().map(|u| u.id);
		if self.owner != owner {
			self.owner = owner;
			self.ids.clear();
		}
		let allowed = |id: Id| {
			state.channel(id).is_some_and(|c| {
				c.kind == 1
					&& c.guild.is_none()
					&& c.recipients.len() == 1
					&& !crate::message_requests::waiting(state, id)
					&& state.user_blocked(c.recipients[0].id) != Some(true)
					&& state.user_ignored(c.recipients[0].id) != Some(true)
			})
		};
		self.ids.retain(|&id| allowed(id));
		let Some(id) = state.selected.filter(|&id| allowed(id)) else {
			return false;
		};
		if self.ids.contains(&id) {
			return false;
		}
		if self.ids.len() >= 12 {
			self.ids.remove(0);
		}
		self.ids.push(id);
		if state.demo && self.ids.len() == 1 {
			self.ids.extend(
				state
					.channels
					.iter()
					.map(|c| c.id)
					.filter(|&x| x != id && allowed(x))
					.take(5),
			);
		}
		true
	}
}
impl MessagingUi {
	pub(super) fn dm_tabs(&mut self, ui: &mut Ui, state: &mut State, commands: &mut Vec<Command>) {
		let p = design::palette(ui);
		let fresh = self.opened_dms.update(state);
		let mut open = None;
		let mut close = None;
		egui::Panel::top("dm-tabs")
			.exact_size(62.)
			.frame(egui::Frame::NONE.fill(p.base))
			.show_separator_line(false)
			.show(ui, |ui| {
				ui.horizontal_centered(|ui| {
					ui.add_space(10.);
					let (plus, hit) = ui.allocate_exact_size(vec2(42., 42.), Sense::click());
					fluid::surface(ui, &hit, plus, 15., p.raised, scene::tone(), false);
					paint_icon(ui, plus.shrink(10.), Icon::Plus, p.text_strong);
					hit.widget_info(|| {
						egui::WidgetInfo::labeled(egui::Role::Button, true, "Открыть чат")
					});
					if hit
						.on_hover_cursor(egui::CursorIcon::PointingHand)
						.on_hover_text("Открыть чат")
						.clicked()
					{
						self.switcher.open(ui.ctx());
					}
					egui::ScrollArea::horizontal()
						.id_salt("dm-opened")
						.auto_shrink([false, false])
						.show(ui, |ui| {
							ui.horizontal_centered(|ui| {
								for &id in &self.opened_dms.ids {
									let Some(ch) = state.channel(id) else {
										continue;
									};
									let name = state.conversation_name(ch);
									let active = state.selected == Some(id);
									let unread = state.unread(id) == Some(true);
									let glyph = font(ui, 15.);
									let width = ui
										.painter()
										.layout_no_wrap(name.into(), glyph.clone(), p.text)
										.size()
										.x
										.clamp(48., 140.)
										+ 89.;
									let (r, rack) =
										ui.allocate_exact_size(vec2(width, 46.), Sense::hover());
									let main = if active {
										r
									} else {
										r.with_max_x(r.right() - 34.)
									};
									let hit = ui.interact(main, rack.id.with(id), Sense::click());
									hit.widget_info(|| {
										egui::WidgetInfo::selected(
											egui::Role::Button,
											true,
											active,
											name,
										)
									});
									let face = if active {
										p.selected
									} else if hit.hovered() || hit.has_focus() {
										p.hover
									} else {
										p.sidebar
									};
									ui.painter().rect_filled(r, 15, face);
									if active || hit.has_focus() {
										ui.painter().add(spectrum::rim(
											r,
											15.,
											1.5,
											spectrum::colors(),
											0.93,
										));
										if active && fresh {
											hit.scroll_to_me(None);
										}
									}
									let av = Rect::from_center_size(
										r.left_center() + vec2(24., 0.),
										vec2(32., 32.),
									);
									let mut child =
										ui.new_child(egui::UiBuilder::new().max_rect(av));
									self.avatars.show_plain(
										&mut child,
										&ch.recipients[0],
										32.,
										state.demo,
									);
									ui.painter()
										.with_clip_rect(
											r.with_max_x(r.right() - 35.).intersect(ui.clip_rect()),
										)
										.text(
											r.left_center() + vec2(49., 0.),
											Align2::LEFT_CENTER,
											name,
											glyph,
											if active || unread {
												p.text_strong
											} else {
												p.text
											},
										);
									if hit
										.on_hover_cursor(egui::CursorIcon::PointingHand)
										.on_hover_text(name)
										.clicked()
									{
										open = Some(id);
									}
									let end = Rect::from_center_size(
										r.right_center() - vec2(18., 0.),
										vec2(30., 32.),
									);
									if active {
										ui.painter().rect_filled(
											Rect::from_center_size(end.center(), vec2(14., 4.)),
											2,
											scene::tone(),
										);
									} else {
										let x = ui.interact(
											end,
											rack.id.with(("close", id)),
											Sense::click(),
										);
										x.widget_info(|| {
											egui::WidgetInfo::labeled(
												egui::Role::Button,
												true,
												format!("Закрыть вкладку {name}"),
											)
										});
										if unread && !x.hovered() {
											ui.painter().circle_filled(end.center(), 4., p.accent);
										} else {
											paint_icon(
												ui,
												end.shrink(8.),
												Icon::Close,
												if x.hovered() { p.text_strong } else { p.muted },
											);
										}
										if x.on_hover_cursor(egui::CursorIcon::PointingHand)
											.on_hover_text("Закрыть вкладку")
											.clicked()
										{
											close = Some(id);
										}
									}
								}
							});
						});
				});
			});
		if let Some(id) = close {
			self.opened_dms.ids.retain(|&x| x != id);
		}
		if let Some(id) = open {
			self.focus_chat = false;
			if let Some(cmd) = state.select(id) {
				commands.push(cmd);
			}
		}
	}
}
// A small map of the real arrangement. The highlighted blocks are messages,
// never clickable placeholders for accounts or actions.
fn layout_map(ui: &Ui, r: Rect, mode: u8, selected: bool) {
	let p = design::palette(ui);
	let paint = ui.painter();
	let shade = mix(p.base, p.text_strong, 0.13);
	let accent = mix(p.accent, scene::tone(), 0.36);
	let bright = mix(accent, p.text_strong, if selected { 0.36 } else { 0.19 });
	paint.rect_filled(r, 8, p.base);
	let mut chat = r.shrink(4.);
	if mode == 1 {
		let rail = chat.with_max_x(chat.left() + 8.);
		paint.rect_filled(rail, 3, mix(p.base, accent, 0.28));
		for i in 0..3 {
			paint.circle_filled(
				rail.center_top() + vec2(0., 6. + i as f32 * 8.),
				1.8,
				if i == 0 { bright } else { p.muted },
			);
		}
		chat.min.x += 10.;
	} else if mode == 3 {
		let tab = (chat.width() - 4.) / 3.;
		for i in 0..3 {
			paint.rect_filled(
				Rect::from_min_size(chat.min + vec2(i as f32 * (tab + 2.), 0.), vec2(tab, 7.)),
				2,
				if i == 1 { bright } else { shade },
			);
		}
		chat.min.y += 10.;
	} else {
		paint.rect_filled(
			chat.with_max_y(chat.top() + 4.),
			2,
			mix(shade, accent, 0.32),
		);
		chat.min.y += 7.;
	}
	if mode != 3 {
		let right = mode == 4;
		let list = if right {
			chat.with_min_x(chat.right() - 14.)
		} else {
			chat.with_max_x(chat.left() + 14.)
		};
		paint.rect_filled(list, 3, shade);
		for i in 0..3 {
			paint.rect_filled(
				Rect::from_min_size(list.min + vec2(2., 4. + i as f32 * 8.), vec2(10., 4.)),
				2,
				if i == 0 {
					bright
				} else {
					mix(shade, p.text_strong, 0.22)
				},
			);
		}
		if right {
			chat.max.x -= 17.;
		} else {
			chat.min.x += 17.;
		}
	}
	for i in 0..3 {
		let single = matches!(mode, 0 | 4);
		let span = chat.width() * if single { 1. } else { [0.76, 0.58, 0.87][i] };
		let x = if i == 1 && mode == 2 {
			chat.right() - span
		} else {
			chat.left()
		};
		let line = Rect::from_min_size(pos2(x, chat.top() + 1. + i as f32 * 9.), vec2(span, 6.));
		let color = if i == 1 {
			bright
		} else {
			mix(shade, p.text_strong, 0.22)
		};
		if single {
			paint.circle_filled(line.left_center() + vec2(3., 0.), 2.8, color);
			paint.rect_filled(line.shrink2(vec2(0., 1.4)).with_min_x(x + 8.), 1, color);
		} else {
			paint.rect_filled(line, 3, color);
		}
	}
	paint.rect_filled(chat.with_min_y(chat.bottom() - 4.), 2, shade);
}

fn layout_picker(ui: &mut Ui, current: u8) -> Option<u8> {
	let p = design::palette(ui);
	let width = ui.available_width();
	let mut choice = None;
	let map_width = if width >= 328. { 86. } else { 66. };
	for (opt, name, hint) in [
		(1, "Панель слева", "Чаты и инструменты рядом"),
		(2, "Диалог", "Свои сообщения справа"),
		(3, "Вкладки", "Беседы в верхнем ряду"),
		(4, "Журнал", "Список чатов справа"),
		(0, "Как в теме", "Расположение задаёт тема"),
	] {
		let selected = current == opt;
		let offset = if width >= 239. { map_width + 24. } else { 12. };
		let subtitle = ui.painter().layout(
			hint.to_owned(),
			FontId::new(13., design::medium_family(ui.ctx())),
			p.muted,
			(width - offset - 40.).max(40.),
		);
		let height = (subtitle.size().y + 43.).max(70.);
		let (tile, hit) = ui.allocate_exact_size(vec2(width, height), Sense::click());
		hit.widget_info(|| {
			egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), selected, name)
		});
		let hot = ui.ctx().animate_bool_with_time(
			hit.id.with("layout"),
			hit.hovered(),
			motion::time(ui.ctx(), 0.14),
		);
		let edge = mix(
			p.accent,
			p.text_strong,
			if ui.visuals().dark_mode { 0.34 } else { 0.08 },
		);
		let fill = if selected {
			mix(p.sidebar, p.accent, 0.20)
		} else {
			mix(p.sidebar, p.raised, 0.28 + hot * 0.55)
		};
		ui.painter().rect_filled(tile, 14, fill);
		ui.painter().rect_stroke(
			tile,
			14,
			(
				if selected { 1.5 } else { 1. },
				if hit.has_focus() {
					p.text_strong
				} else if selected {
					edge
				} else {
					p.border
				},
			),
			StrokeKind::Inside,
		);
		if width >= 239. {
			layout_map(
				ui,
				Rect::from_center_size(
					tile.left_center() + vec2(map_width * 0.5 + 10., 0.),
					vec2(map_width, 52.),
				),
				opt,
				selected,
			);
		}
		let y = tile.center().y - (subtitle.size().y + 22.) * 0.5;
		ui.painter().text(
			pos2(tile.left() + offset, y),
			Align2::LEFT_TOP,
			name,
			font(ui, 15.),
			p.text_strong,
		);
		ui.painter()
			.galley(pos2(tile.left() + offset, y + 22.), subtitle, p.muted);
		let at = tile.right_center() - vec2(21., 0.);
		if selected {
			ui.painter().circle_filled(at, 9.5, p.accent);
			paint_icon(
				ui,
				Rect::from_center_size(at, vec2(14., 14.)),
				Icon::Check,
				p.accent_text,
			);
		} else {
			ui.painter()
				.circle_stroke(at, 7., (1.3, mix(p.border, p.muted, 0.4 + hot * 0.6)));
		}
		if hit
			.on_hover_cursor(egui::CursorIcon::PointingHand)
			.clicked()
			&& !selected
		{
			choice = Some(opt);
		}
		ui.add_space(3.);
	}
	choice
}

impl MessagingUi {
	pub(super) fn use_scene_messages(&mut self) {
		let mut options = normalize(self.deck.unwrap_or(ORBIT));
		options[6] = 0;
		self.deck = Some(options);
		sync(self.deck);
	}
	pub(super) fn set_custom_icons(&mut self, enabled: bool) {
		let mut v = normalize(self.deck.unwrap_or(ORBIT));
		v[3] = u8::from(enabled);
		self.deck = Some(v);
		sync(self.deck);
	}
	pub fn startup_fx(&self) -> bool {
		self.deck.unwrap_or(ORBIT)[4] != 0
	}
	pub fn apply_deck(&mut self, layout: u8) {
		let mut next = match layout {
			1 => ORBIT,
			2 => FLOW,
			3 => TABS,
			4 => JOURNAL,
			_ => CLASSIC,
		};
		// Changing the arrangement must not silently change icons or animations.
		if let Some(old) = self.deck {
			for i in [1, 2, 3, 4, 7] {
				next[i] = old[i];
			}
		}
		self.focus_chat = false;
		self.deck = Some(next);
		sync(self.deck);
	}
	pub(super) fn orbit(&mut self, ui: &mut Ui, state: &mut State, commands: &mut Vec<Command>) {
		let p = design::palette(ui);
		let swatches = spectrum::colors();
		let base = mix(p.base, p.sidebar, 0.33);
		egui::Panel::left("orbit-dock")
			.exact_size(82.)
			.resizable(false)
			.show_separator_line(false)
			.frame(egui::Frame::NONE.fill(base))
			.show(ui, |ui| {
				let bar = ui.max_rect();
				let h = bar.height();
				let tall = h >= 635.;
				let px = if tall {
					76.
				} else {
					((h - 148.) / 6.).clamp(47., 66.)
				};
				let at = |y| pos2(bar.center().x, bar.top() + y);
				let brand = Rect::from_center_size(at(36.), vec2(50., 50.));
				ui.painter().vline(
					bar.right() - 1.,
					bar.y_range(),
					(1., p.border.gamma_multiply(0.56)),
				);
				self.brand(ui, brand, state);
				if tall {
					ui.painter().text(
						at(76.),
						Align2::CENTER_CENTER,
						"X-Cord",
						font(ui, 14.4),
						p.text_strong,
					);
				}
				let start = if tall { 96. } else { 72. };
				let y = |i: usize| start + (i as f32 + 0.5) * px;
				let active = if self.pad.open {
					2
				} else if self.nova_servers || self.guild.is_some() {
					1
				} else {
					0
				};
				let selected = ui.ctx().animate_value_with_time(
					ui.scope_id().with("rail-select"),
					y(active),
					if ACTIVE.get()[7] == 0 {
						0.
					} else {
						motion::time(ui.ctx(), 0.26)
					},
				);
				let marker = Rect::from_center_size(
					pos2(
						bar.left() + 2.5,
						bar.top() + selected - if tall { 10. } else { 0. },
					),
					vec2(4., 31.),
				);
				ui.painter()
					.add(spectrum::lacquer(marker, 2., swatches, 1., 0.22));
				for (i, (ic, title)) in [
					(Icon::Bubble, "Чаты"),
					(Icon::Servers, "Серверы"),
					(Icon::Soundboard, "Саундпад"),
					(Icon::Search, "Поиск"),
				]
				.into_iter()
				.enumerate()
				{
					if icon_button(
						ui,
						Rect::from_center_size(at(y(i)), vec2(78., px - 4.)),
						i,
						ic,
						title,
						active == i,
						tall,
					) {
						match i {
							0 => {
								self.nova_servers = false;
								self.focus_chat = false;
								self.pad.open = false;
								if self.guild.is_some() {
									self.open_home(state, commands)
								}
							}
							1 => {
								self.nova_servers = !self.nova_servers;
								self.pad.open = false;
							}
							2 => self.pad.open = true,
							_ => self.switcher.open(ui.ctx()),
						}
					}
				}
				let sep = start + 4. * px;
				let last = h - 2. * px;
				let middle = ((sep + last) * 0.5).max(last - 53.);
				if last - sep >= 80. {
					ui.painter().hline(
						bar.left() + 23. ..=bar.right() - 23.,
						bar.top() + sep + 4.,
						(1., p.border),
					);
				}
				self.mio_button(
					ui,
					Rect::from_center_size(at(middle - if tall { 7. } else { 0. }), vec2(48., 46.)),
				);
				if tall {
					ui.painter().text(
						at(middle + 26.),
						Align2::CENTER_CENTER,
						"Мио",
						font(ui, 12.5),
						p.text_strong,
					);
				}
				if icon_button(
					ui,
					Rect::from_center_size(at(last + 0.5 * px), vec2(78., px - 4.)),
					4,
					Icon::Palette,
					"Студия",
					self.studio_open,
					tall,
				) {
					self.studio_tab = 6;
					self.studio_open = !self.studio_open;
					self.mio_open = false;
				}
				if icon_button(
					ui,
					Rect::from_center_size(at(last + 1.5 * px), vec2(78., px - 4.)),
					5,
					Icon::Gear,
					"Настройки",
					self.settings.open,
					tall,
				) {
					self.settings.open = true;
				}
			});
	}

	/// The same selected DM and channel IDs drive the jump strip and the list.
	pub(super) fn jump_strip(&mut self, ui: &mut Ui, state: &State, ids: &[Id]) -> Option<Id> {
		let mut picked = None;
		let width = ui.available_width();
		if ACTIVE.get()[5] == 0 || ids.len() < 2 || width < 207. || ui.available_height() < 410. {
			return None;
		}
		let p = design::palette(ui);
		let n = ((width / 52.) as usize).min(ids.len()).min(6);
		let (r, rack) = ui.allocate_exact_size(vec2(width, 56.), Sense::hover());
		let step = width / n as f32;
		for (i, &id) in ids.iter().take(n).enumerate() {
			let Some(ch) = state.channel(id) else {
				continue;
			};
			let Some(user) = ch.recipients.first() else {
				continue;
			};
			let mid = r.min + vec2(step * (i as f32 + 0.5), 25.);
			let hit = ui.interact(
				Rect::from_center_size(mid, vec2(step - 2., 50.)),
				rack.id.with(id),
				Sense::click(),
			);
			let name = state.conversation_name(ch);
			hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
			let hot = hit.hovered() || hit.has_focus();
			let k = ui.ctx().animate_bool_with_time(
				hit.id.with("orb"),
				hot,
				motion::time(ui.ctx(), 0.18),
			);
			let avatar =
				Rect::from_center_size(mid - vec2(0., k * 2.), egui::Vec2::splat(33. + 3. * k));
			let mut child = ui.new_child(egui::UiBuilder::new().max_rect(avatar));
			let ring = state.unread(id) == Some(true) || state.selected == Some(id) || hot;
			ui.painter().add(spectrum::rim(
				avatar.expand(3.),
				24.,
				if ring { 1.8 } else { 1. },
				spectrum::colors(),
				if ring { 0.93 } else { 0.12 },
			));
			self.avatars
				.show_plain(&mut child, user, avatar.width(), state.demo);
			if state.selected == Some(id) {
				ui.painter().rect_filled(
					Rect::from_center_size(mid + vec2(0., 24.), vec2(15., 3.)),
					2,
					p.accent,
				);
			}
			if hit
				.on_hover_cursor(egui::CursorIcon::PointingHand)
				.on_hover_text(name)
				.clicked()
			{
				picked = Some(id)
			}
		}
		picked
	}

	pub(super) fn deck_settings(&mut self, ui: &mut Ui) {
		let p = design::palette(ui);
		let mut v = normalize(self.deck.unwrap_or(ORBIT));
		let before = v;
		ui.label(design::semibold(ui, "Расположение чатов", 17.));
		let width = ui.available_width();
		ui.add_space(4.);
		if let Some(opt) = layout_picker(ui, v[0]) {
			self.apply_deck(opt);
			v = self.deck.unwrap();
		}
		if v[0] == 3 {
			ui.label(
				egui::RichText::new("Нажми «Диалоги», чтобы открыть список. Плюс откроет поиск.")
					.size(13.5)
					.color(p.muted),
			);
		}
		ui.add_space(9.);
		ui.label(design::semibold(ui, "Поверхность кнопок", 16.));
		if let Some(i) = design::segmented(ui, &["Обычная", "Жидкая", "Сатин"], v[1] as usize)
		{
			v[1] = i as u8;
		}
		if v[1] != 0 {
			design::slider_row(ui, "Сила блика", None, &mut v[2], 0..=100, "%");
		}
		ui.add_space(3.);
		let (bar, rack) = ui.allocate_exact_size(vec2(width, 62.), Sense::hover());
		ui.painter().rect_filled(bar, 16, p.base);
		let size = (width / 5. - 6.).clamp(28., 45.);
		for (i, ic) in [
			Icon::Phone,
			Icon::Microphone,
			Icon::Video,
			Icon::Soundboard,
			Icon::Send,
		]
		.into_iter()
		.enumerate()
		{
			let rect = Rect::from_center_size(
				bar.center() + vec2((i as f32 - 2.) * (size + 6.), 0.),
				vec2(size, size),
			);
			let hit = ui.interact(rect, rack.id.with(i), Sense::click());
			let active = i == 4;
			let col = if active { p.accent } else { p.raised };
			fluid::surface(ui, &hit, rect, 16., col, scene::tone(), active);
			paint_icon(
				ui,
				fluid::glyph_rect(&hit, rect.shrink(size * 0.25)),
				ic,
				if active { p.accent_text } else { p.text_strong },
			);
			hit.on_hover_text("Пример кнопки. Нажатие ничего не отправит.");
		}
		if design::secondary_icon_button(ui, Icon::Apps, "Значки и размер кнопок").clicked()
		{
			self.studio_tab = 2;
		}
		ui.add_space(7.);
		ui.label(design::semibold(ui, "Сообщения", 16.));
		if let Some(i) = design::segmented(
			ui,
			&["Из темы", "Карточки", "Облака", "Записи"],
			v[6] as usize,
		) {
			v[6] = i as u8;
			if i != 0 {
				self.reading_preferences.compact_messages = false;
				if scene::state()[6] == 0 {
					self.adjust_scene(6, 1);
				}
			}
		}
		for (i, title, detail) in [
			(
				5,
				"Быстрые контакты",
				"Аватары над списком личных сообщений",
			),
			(7, "Движение при выборе", "Подсветка при смене чата"),
			(
				4,
				"Анимация запуска",
				"Короткая заставка при открытии X-Cord",
			),
		] {
			let mut enabled = v[i] != 0;
			design::switch(ui, title, Some(detail), &mut enabled);
			v[i] = u8::from(enabled);
		}
		if before != v {
			self.deck = Some(v);
			sync(self.deck);
			ui.ctx().request_repaint();
		}
		if design::secondary_button(ui, "Показать заставку").clicked() {
			self.intro_replay = Some(ui.input(|i| i.time));
			ui.ctx().request_repaint();
		}
	}
}

pub(super) fn message_style() -> u8 {
	ACTIVE.get()[6]
}
pub(super) fn stagger(original: bool) -> bool {
	match mode() {
		1 | 3 | 4 => false,
		2 => true,
		_ => original,
	}
}
pub(super) fn bubble(
	ui: &Ui,
	r: Rect,
	own: bool,
	fill: C,
	opacity: f32,
	radius: u8,
	chat: [u8; 10],
) -> Option<Shape> {
	let v = ACTIVE.get();
	if v[6] == 0 || r.width() < 60. || r.height() < 24. {
		return None;
	}
	let mut parts = Vec::with_capacity(6);
	let p = design::palette(ui);
	let dark = ui.visuals().dark_mode;
	let palette = spectrum::colors();
	let tint = if own {
		mix(p.accent, palette[2], 0.35)
	} else {
		palette[0]
	};
	let base = if dark {
		mix(fill, p.base, if own { 0.28 } else { 0.11 })
	} else {
		mix(fill, C::WHITE, 0.31)
	};
	let material = spectrum::get();
	let alpha = opacity.max(if dark { 0.68 } else { 0.8 });
	let outline = chat[7] != 0;
	let edge = f32::from(material.edge) / 100.;
	let curve = radius as f32;
	if v[6] == 3 {
		parts.push(Shape::rect_filled(
			r,
			6,
			mix(base, p.sidebar, 0.5).gamma_multiply(alpha.max(0.86)),
		));
		parts.push(Shape::rect_filled(
			r.with_max_x(r.left() + 3.),
			2,
			if dark { tint } else { p.accent },
		));
		parts.push(Shape::line_segment(
			[r.left_bottom() + vec2(4., 0.), r.right_bottom()],
			(1., mix(p.border, tint, 0.16)),
		));
	} else if v[6] == 1 {
		let strength = material.tint as f32 * if own { 0.0026 } else { 0.0007 };
		let col = palette.map(|c| mix(base, c, strength));
		parts.push(Shape::rect_filled(
			r.translate(vec2(0., 1.5)),
			curve,
			C::from_black_alpha(if dark { 22 } else { 12 }),
		));
		parts.push(spectrum::lacquer(
			r,
			curve,
			col,
			alpha,
			if design::built_in_glass() {
				0.083
			} else {
				0.028
			},
		));
		let border = if outline {
			0.84
		} else if own {
			0.32
		} else {
			0.15
		};
		parts.push(spectrum::rim(
			r,
			curve,
			if outline { 1.4 } else { 1. },
			palette,
			edge * border,
		));
	} else {
		let sharp = radius.min(6);
		let mut rounding = egui::CornerRadius::same(radius);
		if own {
			rounding.se = sharp
		} else {
			rounding.sw = sharp
		}
		let bg = mix(base, tint, if own { 0.12 } else { 0.015 });
		parts.push(Shape::rect_filled(r, rounding, bg.gamma_multiply(alpha)));
		if outline {
			parts.push(Shape::rect_stroke(
				r,
				rounding,
				(1., mix(bg, tint, 0.6).gamma_multiply(alpha)),
				StrokeKind::Inside,
			));
		}
	}
	if own && chat[5] != 0 && v[6] != 3 {
		let light = Rect::from_center_size(
			r.left_center() + vec2(2., 0.),
			vec2(3., (r.height() * 0.42).min(42.)),
		);
		parts.push(Shape::rect_filled(light, 2, mix(tint, p.text_strong, 0.48)));
	}
	Some(Shape::Vec(parts))
}

#[cfg(test)]
mod tests {
	#[test]
	fn tabs_follow_visited_dms_and_discard_invalid_channels() {
		use super::*;
		let mut state = test_support::demo_state();
		state.demo = false;
		let mut tabs = OpenTabs::default();
		let _ = state.select(Id(22));
		assert!(tabs.update(&state));
		assert!(!tabs.update(&state));
		assert_eq!(tabs.ids, vec![Id(22)]);
		let i = state.channel_index(Id(22)).unwrap();
		state.channels[i].kind = 3;
		assert!(!tabs.update(&state));
		assert!(tabs.ids.is_empty());
	}
	#[test]
	fn changing_layout_keeps_manual_icons_and_launch_animation() {
		use super::*;
		let mut m = MessagingUi::default();
		m.deck = Some([1, 1, 50, 0, 0, 1, 1, 0]);
		for n in [2, 4, 3, 0, 1] {
			m.apply_deck(n);
			assert!(!fluid::custom_icons());
			assert!(!m.startup_fx());
		}
		m.set_custom_icons(true);
		assert!(fluid::custom_icons());
		m.use_scene_messages();
		assert_eq!(message_style(), 0);
		assert_eq!(mode(), 1);
		assert!(fluid::custom_icons());
		sync(None);
	}
	#[test]
	fn settings_bounds_and_layouts() {
		use super::*;
		assert_eq!(normalize([255; 8]), [4, 2, 100, 1, 1, 1, 3, 1]);
		let mut m = MessagingUi::default();
		for n in 0..=4 {
			m.apply_deck(n);
			assert_eq!(mode(), n);
			assert_eq!(stagger(false), n == 2)
		}
		sync(None);
	}
}
