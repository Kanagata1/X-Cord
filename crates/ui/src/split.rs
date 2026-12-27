use crate::{
	MessagingUi, design,
	icons::{self, Icon},
	menu::{self, Item},
	shortcuts,
	timeline::TimelineView,
};
use client_core::{Command, State};
use egui::{CornerRadius, Stroke, UiBuilder, vec2};
use model::Id;
use std::time::Instant;

pub(super) const MIN_BODY: f32 = 760.0;
const MIN_CHAT: f32 = 352.0;
const MIN_MAIN: f32 = 360.0;
const HEADER: f32 = 48.0;
const COMPOSER: f32 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Pair {
	pub parent: Id,
	pub thread: Id,
	pub open: Id,
	pub forum: bool,
}

#[derive(Default)]
pub(super) struct Split {
	pair: Option<Pair>,
	full: Option<Id>,
	view: TimelineView,
	scroll: crate::scroll::Session,
	activate: Option<(Id, bool)>,
}

impl Split {
	pub fn pair(&self) -> Option<Pair> {
		self.pair
	}
	pub fn activate(&mut self, channel: Id) {
		self.activate = Some((channel, false));
	}
	pub fn close(&mut self) {
		*self = Self::default();
	}
}

fn chat_panel(ui: &egui::Ui, id: &'static str, main: f32) -> egui::Panel {
	let room = ui.available_width();
	let main = main + design::SEAM;
	let most = (room - main).max(MIN_CHAT);
	let colors = design::window_palette(ui);
	egui::Panel::right(id)
		.resizable(true)
		.default_size((room * 0.42).clamp(MIN_CHAT, 480.0).min(most) + design::SEAM)
		.size_range(MIN_CHAT + design::SEAM..=most + design::SEAM)
		.show_separator_line(false)
		.frame(
			egui::Frame::new()
				.fill(if design::has_section_background(ui) {
					design::section_surface(ui, colors.chat, design::ImageSection::MessageList)
				} else {
					colors.chat
				})
				.corner_radius(sheet_radius(ui))
				.outer_margin(seam_margin()),
		)
}

pub(super) fn sheet_radius(ui: &egui::Ui) -> CornerRadius {
	if design::has_window_background(ui) {
		return CornerRadius::ZERO;
	}
	CornerRadius {
		nw: 8,
		sw: 8,
		..CornerRadius::ZERO
	}
}

pub(super) fn seam_margin() -> egui::Margin {
	egui::Margin {
		left: design::SEAM as i8,
		..egui::Margin::ZERO
	}
}

pub(super) fn show_sheet<R>(
	ui: &mut egui::Ui,
	panel: egui::Panel,
	id: &'static str,
	settled: bool,
	content: impl FnOnce(&mut egui::Ui) -> R,
) {
	let under = design::window_palette(ui).base;
	crate::motion::glide(
		ui,
		egui::Id::unique(("sheet-motion", id)),
		vec2(28.0, 0.0),
		under,
		settled,
		|ui| panel.show(ui, content),
	);
}

fn contain(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
	let rect = ui.max_rect();
	let mut inner = ui.new_child(UiBuilder::new().max_rect(rect));
	inner.set_clip_rect(rect.intersect(ui.clip_rect()));
	content(&mut inner);
	ui.allocate_rect(rect, egui::Sense::hover());
}

fn header<R>(ui: &mut egui::Ui, id: &'static str, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
	let border = design::palette(ui).border;
	egui::Panel::top(id)
		.exact_size(HEADER)
		.show_separator_line(false)
		.frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 0)))
		.show(ui, |ui| {
			let rect = ui.max_rect();
			ui.painter().hline(
				rect.x_range().expand(16.0),
				rect.bottom(),
				Stroke::new(1.0, border),
			);
			ui.horizontal_centered(content).inner
		})
		.inner
}

impl MessagingUi {
	pub(super) fn sync_split(
		&mut self,
		state: &mut State,
		width: f32,
		commands: &mut Vec<Command>,
	) -> Option<Pair> {
		let selected = state.selected;
		if self.split.full.is_some() && self.split.full != selected {
			self.split.full = None;
		}
		let kept = self.split.pair.filter(|pair| {
			Some(pair.open) == selected && state.split_parent(pair.thread) == Some(pair.parent)
		});
		let pair = kept.or_else(|| {
			let thread = selected.filter(|id| self.split.full != Some(*id))?;
			let parent = state.split_parent(thread)?;
			Some(Pair {
				parent,
				thread,
				open: thread,
				forum: state.is_forum(parent),
			})
		});
		if width < MIN_BODY {
			// Keep the pair, so widening the window brings the split back.
			self.split.pair = pair;
			return None;
		}
		if self.split.pair != pair && pair.is_none() {
			// The view that already shows the open conversation keeps its place in it.
			if self.split.view.shows(selected) {
				self.swap_split_views();
			}
			let full = self.split.full;
			self.split.close();
			self.split.full = full;
		}
		self.split.pair = pair;
		let beside = pair.filter(|pair| !pair.forum).map(|pair| {
			if pair.open == pair.thread {
				pair.parent
			} else {
				pair.thread
			}
		});
		if let Some(beside) = beside
			&& (self.split.view.shows(selected) || self.timeline.shows(Some(beside)))
		{
			self.swap_split_views();
		}
		if let Some(command) = state.keep_beside(beside, Instant::now()) {
			commands.push(command);
		}
		pair
	}

	fn swap_split_views(&mut self) {
		self.timeline.trade_places(&mut self.split.view);
		std::mem::swap(&mut self.scroll, &mut self.split.scroll);
	}

	pub(super) fn finish_split(&mut self, state: &mut State, commands: &mut Vec<Command>) {
		let Some((channel, composer)) = self.split.activate.take() else {
			return;
		};
		if state.selected == Some(channel) {
			return;
		}
		if let Some(command) = state.activate_beside(channel) {
			commands.push(command);
		}
		if state.selected == Some(channel) {
			if let Some(pair) = &mut self.split.pair {
				pair.open = channel;
			}
			self.swap_split_views();
			// The switch itself is not a visit: only pressing the composer moves the caret.
			self.navigation_channel = Some(channel);
			self.focus_switched_composer = composer;
		}
	}

	pub(super) fn split_thread(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		pair: Pair,
		commands: &mut Vec<Command>,
	) {
		let panel = chat_panel(ui, "split-chat", MIN_MAIN);
		show_sheet(ui, panel, "split-chat", false, |ui| {
			contain(ui, |ui| {
				let Some(thread) = state.channel(pair.thread).cloned() else {
					return;
				};
				let mut close = false;
				header(ui, "split-chat-header", |ui| {
					ui.spacing_mut().item_spacing.x = 8.0;
					if !pair.forum {
						icons::inline(ui, Icon::Thread, 20.0, design::palette(ui).muted);
					}
					close = self.split_title(ui, state, &thread);
				});
				if close {
					if let Some(command) = state.select(pair.parent) {
						commands.push(command);
					}
					return;
				}
				if pair.open == pair.thread {
					self.conversation(ui, state, pair.thread, commands, None);
				} else {
					self.other_column(ui, state, pair.thread, commands);
				}
			});
		});
	}

	fn split_title(&mut self, ui: &mut egui::Ui, state: &State, thread: &model::Channel) -> bool {
		let view = shortcuts::ShortcutView::new(
			&self.channel_preferences,
			self.shortcuts_available(state),
		);
		let mut close = false;
		let (menu, full) = (&mut self.channel_menu, &mut self.split.full);
		title_row(ui, &thread.name, |ui| {
			close = icons::button(ui, Icon::Close, 28.0, "split-close-chat").clicked();
			let more = icons::button(ui, Icon::More, 28.0, "split-more");
			menu.thread_dropdown(&more, state, thread, view, |ui| {
				if Item::key("split-open-full-view")
					.icon(Icon::External)
					.pick(ui)
				{
					*full = Some(thread.id);
				}
				menu::separator(ui);
			});
		});
		if self.split.full == Some(thread.id) {
			self.split.pair = None;
		}
		close
	}

	pub(super) fn split_voice_chat(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		channel: Id,
		commands: &mut Vec<Command>,
	) {
		let panel = chat_panel(ui, "voice-chat", MIN_MAIN);
		show_sheet(ui, panel, "voice-chat", false, |ui| {
			contain(ui, |ui| {
				let name = state
					.channel(channel)
					.map(|channel| channel.name.clone())
					.unwrap_or_default();
				header(ui, "voice-chat-header", |ui| {
					ui.spacing_mut().item_spacing.x = 8.0;
					icons::inline(ui, Icon::Bubble, 20.0, design::palette(ui).muted);
					title_row(ui, &name, |ui| {
						if icons::button(ui, Icon::Close, 28.0, "split-close-chat").clicked() {
							self.voice_chat_open = false;
						}
					});
				});
				self.conversation(ui, state, channel, commands, None);
			});
		});
	}

	pub(super) fn other_column(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		channel: Id,
		commands: &mut Vec<Command>,
	) {
		let area = ui.max_rect();
		let mut composer = false;
		let dock = crate::composer_dock::Dock::show(ui, |ui| {
			let shown = egui::Panel::bottom("other-composer")
				.show_separator_line(false)
				.frame(egui::Frame::new().inner_margin(crate::composer_dock::MARGIN))
				.show(ui, |ui| composer_stand_in(ui, state, channel));
			composer = shown.inner;
			shown.response.rect
		});
		if state.beside_loaded(channel) {
			self.swap_split_views();
			state.with_beside(channel, |state| {
				self.conversation_timeline(ui, state);
				// Requests that need the open conversation wait until this column is pressed.
				for code in std::mem::take(&mut self.timeline.invite_requests) {
					if let Some(command) = state.request_invite(code) {
						commands.push(command);
					}
				}
			});
			let wants_page = std::mem::take(&mut self.timeline.load_older)
				| std::mem::take(&mut self.timeline.load_newer);
			self.timeline.fill_newer = false;
			self.timeline.latest = false;
			self.swap_split_views();
			// Scrolling past the loaded page needs the conversation's own history requests.
			if wants_page && ui.rect_contains_pointer(area) {
				self.split.activate = Some((channel, false));
			}
		} else {
			crate::timeline::loading_messages(ui, self.reading_preferences.compact_messages);
		}
		dock.finish(ui);
		let pressed = ui.input(|input| input.pointer.any_pressed());
		if composer || (pressed && ui.rect_contains_pointer(area)) {
			self.split.activate = Some((channel, composer));
		}
	}

	pub(super) fn split_parent_header(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		pair: Pair,
		commands: &mut Vec<Command>,
	) {
		let open = state.selected.replace(pair.parent);
		self.channel_header(ui, state, false, false, true, false, commands);
		if self.split.pair.is_none() {
			// The header asked for room; the parent stays as the only conversation.
			state.selected = open;
			if let Some(command) = state.select(pair.parent) {
				commands.push(command);
			}
		} else if state.selected == Some(pair.parent) {
			state.selected = open;
		}
	}
}

fn title_row(ui: &mut egui::Ui, title: &str, actions: impl FnOnce(&mut egui::Ui)) {
	ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
		ui.spacing_mut().item_spacing.x = 4.0;
		actions(ui);
		ui.add_space(4.0);
		ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
			let color = design::palette(ui).text_strong;
			ui.add(
				egui::Label::new(design::semibold(ui, title, 15.0).color(color))
					.truncate()
					.selectable(false),
			);
		});
	});
}

fn composer_stand_in(ui: &mut egui::Ui, state: &State, channel: Id) -> bool {
	let colors = design::palette(ui);
	let (rect, response) =
		ui.allocate_exact_size(vec2(ui.available_width(), COMPOSER), egui::Sense::click());
	let enabled = state.can_send(channel);
	let hint = crate::composer_hint(state, channel);
	response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &hint));
	ui.painter().rect(
		rect,
		8,
		colors.raised,
		Stroke::new(1.0, colors.border),
		egui::StrokeKind::Inside,
	);
	let mut inner = ui.new_child(
		UiBuilder::new()
			.max_rect(rect.shrink2(vec2(14.0, 0.0)))
			.layout(egui::Layout::left_to_right(egui::Align::Center)),
	);
	inner.spacing_mut().item_spacing.x = 12.0;
	icons::inline(&mut inner, Icon::Attach, 20.0, colors.muted);
	inner.add(
		egui::Label::new(egui::RichText::new(hint).color(colors.muted))
			.truncate()
			.selectable(false),
	);
	enabled && response.is_pointer_button_down_on() || response.clicked()
}
