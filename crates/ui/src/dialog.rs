use crate::{design, icons};
use egui::{Color32, RichText, Stroke};

// Dialog-flavoured names for the shared primitives, so call sites read as dialog chrome.
pub use crate::design::{ButtonKind as Action, button as action};
pub use crate::design::{Level, hint, input, label, notice};

pub const RADIUS: u8 = 16;
pub const PAD: f32 = 20.0;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Tone {
	#[default]
	Neutral,
	Danger,
}

pub fn frame(ctx: &egui::Context) -> egui::Frame {
	let colors = design::palette_for(ctx);
	egui::Frame::new()
		.fill(colors.chat.to_opaque())
		.stroke(Stroke::new(1.0, colors.border))
		.corner_radius(RADIUS)
		.shadow(ctx.style_of(ctx.theme()).visuals.window_shadow)
		.inner_margin(0)
}

pub fn backdrop(ctx: &egui::Context) -> Color32 {
	let _ = ctx;
	Color32::from_black_alpha(150)
}

pub struct Dialog {
	id: egui::Id,
	title: String,
	subtitle: Option<String>,
	tone: Tone,
	icon: Option<icons::Icon>,
	width: f32,
	dismissable: bool,
}

pub struct Response<R> {
	pub inner: R,
	pub close: bool,
}

impl Dialog {
	pub fn new(id: impl std::hash::Hash + std::fmt::Debug, title: impl Into<String>) -> Self {
		Self {
			id: egui::Id::unique(id),
			title: title.into(),
			subtitle: None,
			tone: Tone::Neutral,
			icon: None,
			width: 440.0,
			dismissable: true,
		}
	}
	pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
		self.subtitle = Some(subtitle.into());
		self
	}
	pub fn icon(mut self, icon: icons::Icon) -> Self {
		self.icon = Some(icon);
		self
	}
	pub fn danger(mut self) -> Self {
		self.tone = Tone::Danger;
		self
	}
	pub fn width(mut self, width: f32) -> Self {
		self.width = width;
		self
	}
	pub fn show<R>(self, ctx: &egui::Context, add: impl FnOnce(&mut Body<'_>) -> R) -> Response<R> {
		self.show_inner(ctx, None::<fn(&mut egui::Ui)>, add)
	}
	pub fn show_with_toolbar<R>(
		self,
		ctx: &egui::Context,
		add: impl FnOnce(&mut Body<'_>) -> R,
		toolbar: impl FnOnce(&mut egui::Ui),
	) -> Response<R> {
		self.show_inner(ctx, Some(toolbar), add)
	}
	fn show_inner<R, T>(
		self,
		ctx: &egui::Context,
		toolbar: Option<T>,
		add: impl FnOnce(&mut Body<'_>) -> R,
	) -> Response<R>
	where
		T: FnOnce(&mut egui::Ui),
	{
		let Self {
			id,
			title,
			subtitle,
			tone,
			icon,
			width,
			dismissable,
		} = self;
		let available = ctx.content_rect().size();
		let width = width.min(available.x - 32.0).max(200.0);
		let mut close = false;
		let mut toolbar = toolbar;
		let modal = egui::Modal::new(id)
			.backdrop_color(backdrop(ctx))
			.frame(frame(ctx))
			.show(ctx, |ui| {
				ui.set_width(width);
				ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
				ui.spacing_mut().item_spacing.y = 8.0;
				close |= if let Some(toolbar) = toolbar.take() {
					toolbar_header(ui, &title, tone, icon, dismissable, toolbar)
				} else {
					header(ui, &title, subtitle.as_deref(), tone, icon, dismissable)
				};
				let mut body = Body {
					ui,
					available_height: available.y,
					footer_drawn: false,
				};
				let inner = add(&mut body);
				if !body.footer_drawn {
					body.ui.add_space(PAD);
				}
				inner
			});
		// A centred modal positions itself from the previous pass's size, so the first pass
		// after opening would paint the dialog off-centre. Re-run instead of showing the jump.
		let size = modal.response.rect.size();
		let key = id.with("dialog-size");
		let settled = ctx
			.data(|data| data.get_temp::<egui::Vec2>(key))
			.is_some_and(|previous| (previous - size).length() < 0.5);
		if !settled {
			ctx.data_mut(|data| data.insert_temp(key, size));
			if !ctx.will_discard() {
				ctx.request_discard("dialog layout settling");
			}
		}
		let close = close || modal.should_close();
		Response {
			inner: modal.inner,
			close,
		}
	}
}

pub struct Body<'a> {
	ui: &'a mut egui::Ui,
	available_height: f32,
	footer_drawn: bool,
}

impl Body<'_> {
	pub fn available_height(&self) -> f32 {
		self.available_height
	}
	pub fn content<R>(&mut self, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
		egui::Frame::new()
			.inner_margin(egui::Margin {
				left: PAD as i8,
				right: PAD as i8,
				top: 0,
				bottom: 0,
			})
			.show(self.ui, |ui| {
				ui.set_width(ui.available_width());
				add(ui)
			})
			.inner
	}
	pub fn scroll_height(&self, reserved: f32) -> f32 {
		(self.available_height - reserved).clamp(120.0, 620.0)
	}
	pub fn scroll<R>(&mut self, reserved: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
		let max = self.scroll_height(reserved);
		self.content(|ui| {
			egui::ScrollArea::vertical()
				.max_height(max)
				.auto_shrink([false, true])
				.animated(false)
				.show(ui, |ui| {
					ui.set_width(ui.available_width());
					add(ui)
				})
				.inner
		})
	}
	pub fn footer<R>(&mut self, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
		self.footer_drawn = true;
		let colors = design::palette(self.ui);
		self.ui.add_space(PAD - 8.0);
		egui::Frame::new()
			.fill(colors.sidebar.to_opaque())
			.stroke(Stroke::new(1.0, colors.border))
			.corner_radius(egui::CornerRadius {
				nw: 0,
				ne: 0,
				sw: RADIUS,
				se: RADIUS,
			})
			.inner_margin(egui::Margin {
				left: PAD as i8,
				right: PAD as i8,
				top: 16,
				bottom: 16,
			})
			.show(self.ui, |ui| {
				ui.set_width(ui.available_width());
				ui.spacing_mut().item_spacing.x = 8.0;
				// A right-to-left row with centred children fills all the height it is offered.
				// Inside a modal that is the previous frame's size, so a plain `with_layout`
				// made the strip keep the height of the tallest page shown so far. Offer one
				// button row instead; taller children still grow it.
				let size = egui::vec2(ui.available_width(), design::BUTTON_HEIGHT);
				ui.allocate_ui_with_layout(
					size,
					egui::Layout::right_to_left(egui::Align::Center),
					add,
				)
				.inner
			})
			.inner
	}
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShellRegion {
	Navigation { compact: bool },
	SaveBar,
	Body,
}

pub struct SettingsShell {
	id: egui::Id,
	save_bar: bool,
}

impl SettingsShell {
	pub fn new(id: impl std::hash::Hash + std::fmt::Debug) -> Self {
		Self {
			id: egui::Id::unique(id),
			save_bar: false,
		}
	}
	pub fn save_bar(mut self, visible: bool) -> Self {
		self.save_bar = visible;
		self
	}
	pub fn show(
		self,
		ctx: &egui::Context,
		mut add: impl FnMut(&mut egui::Ui, ShellRegion),
	) -> bool {
		let Self { id, save_bar } = self;
		let colors = design::palette_for(ctx);
		let size = ctx.content_rect().size();
		let width = (size.x - 32.0).clamp(260.0, 1160.0);
		let height = (size.y - 32.0).max(220.0);
		let wide = width >= 720.0;
		let mut close = false;
		let modal = egui::Modal::new(id)
			.backdrop_color(backdrop(ctx))
			.frame(frame(ctx))
			.show(ctx, |ui| {
				ui.set_width(width);
				ui.set_height(height);
				ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
				ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
				if wide {
					egui::Panel::left(id.with("navigation"))
						.exact_size(220.0)
						.resizable(false)
						.show_separator_line(false)
						.frame(
							egui::Frame::new()
								.fill(colors.sidebar.to_opaque())
								.corner_radius(egui::CornerRadius {
									nw: RADIUS,
									sw: RADIUS,
									ne: 0,
									se: 0,
								})
								.inner_margin(egui::Margin::symmetric(12, 28)),
						)
						.show(ui, |ui| {
							// Long page lists (and short windows) scroll instead of clipping
							// the destructive entry at the bottom.
							egui::ScrollArea::vertical()
								.id_salt(id.with("navigation-scroll"))
								.auto_shrink([false, false])
								.show(ui, |ui| add(ui, ShellRegion::Navigation { compact: false }));
						});
				}
				egui::CentralPanel::default()
					.frame(egui::Frame::new().inner_margin(egui::Margin {
						left: if wide { 32 } else { 16 },
						right: if wide { 64 } else { 16 },
						top: if wide { 40 } else { 16 },
						bottom: 24,
					}))
					.show(ui, |ui| {
						if wide {
							let rect = egui::Rect::from_min_size(
								ui.max_rect().right_top() + egui::vec2(16.0, 0.0),
								egui::vec2(40.0, 64.0),
							);
							let mut close_ui = ui.new_child(
								egui::UiBuilder::new()
									.id_salt("settings-close")
									.max_rect(rect),
							);
							close = crate::settings::close_control(&mut close_ui).clicked();
						} else {
							ui.horizontal_top(|ui| {
								let width = (ui.available_width() - 48.0).max(120.0);
								ui.allocate_ui_with_layout(
									egui::vec2(width, 0.0),
									egui::Layout::top_down(egui::Align::Min),
									|ui| {
										ui.set_width(width);
										add(ui, ShellRegion::Navigation { compact: true });
									},
								);
								close = crate::settings::close_control(ui).clicked();
							});
							ui.add_space(8.0);
						}
						if save_bar {
							egui::Panel::bottom(id.with("save-bar"))
								.frame(egui::Frame::NONE)
								.show_separator_line(false)
								.resizable(false)
								.show(ui, |ui| add(ui, ShellRegion::SaveBar));
						}
						add(ui, ShellRegion::Body);
					});
			});
		close || modal.should_close()
	}
}

pub fn save_bar_frame(ctx: &egui::Context) -> egui::Frame {
	let colors = design::palette_for(ctx);
	egui::Frame::new()
		.fill(colors.base.to_opaque())
		.stroke(Stroke::new(1.0, colors.border))
		.corner_radius(10)
		.shadow(ctx.style_of(ctx.theme()).visuals.window_shadow)
		.inner_margin(egui::Margin::symmetric(14, 12))
		.outer_margin(egui::Margin {
			left: 0,
			right: 0,
			top: 8,
			bottom: 8,
		})
}

pub fn settings_page<R>(
	ui: &mut egui::Ui,
	id_salt: impl std::hash::Hash + std::fmt::Debug,
	add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
	let page = egui::Id::unique(&id_salt);
	let body = ui.available_rect_before_wrap();
	// The scroll bar sits beside the page, not over the right edge of its cards.
	let mut gutter = body;
	gutter.max.x += SCROLL_GUTTER;
	let mut scroll = ui.new_child(
		egui::UiBuilder::new()
			.id_salt("settings-page")
			.max_rect(gutter)
			.layout(egui::Layout::top_down(egui::Align::Min)),
	);
	let inner = egui::ScrollArea::vertical()
		.id_salt(id_salt)
		.auto_shrink([false, false])
		.show(&mut scroll, |ui| {
			page_fade(ui, page);
			ui.set_max_width(body.width());
			fixed_width(ui, |ui| {
				let inner = add(ui);
				ui.add_space(24.0);
				inner
			})
		})
		.inner;
	ui.advance_cursor_after_rect(body);
	inner
}

const SCROLL_GUTTER: f32 = 14.0;

pub fn page_fade(ui: &mut egui::Ui, page: egui::Id) {
	let ctx = ui.ctx().clone();
	let now = ctx.input(|input| input.time);
	let duration = f64::from(ui.style().animation_time) * 1.5;
	let start = ctx.data_mut(|data| {
		let slot = data.get_temp_mut_or_insert_with(egui::Id::unique("settings-page-fade"), || {
			(page, f64::NEG_INFINITY)
		});
		if slot.0 != page {
			*slot = (page, now);
		}
		slot.1
	});
	if duration <= 0.0 || now - start >= duration {
		return;
	}
	let t = ((now - start) / duration).clamp(0.0, 1.0) as f32;
	// Opacity only: the layout never moves, so click targets stay put while it settles.
	ui.multiply_opacity(egui::lerp(0.35..=1.0, egui::emath::easing::cubic_out(t)));
	ctx.request_repaint();
}

pub fn danger_nav_item(ui: &mut egui::Ui, label: &str) -> egui::Response {
	let label = crate::i18n::translate_if_key(label);
	let colors = design::palette(ui);
	let (rect, response) =
		ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), egui::Sense::click());
	response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label));
	let tint = if ui.is_enabled() {
		colors.danger
	} else {
		colors.danger.gamma_multiply(0.45)
	};
	if ui.is_enabled() && (response.hovered() || response.has_focus()) {
		ui.painter()
			.rect_filled(rect, 8, colors.danger.gamma_multiply(0.16));
	}
	icons::paint(
		ui.painter(),
		icons::Icon::Trash,
		egui::Rect::from_center_size(
			egui::pos2(rect.left() + 21.0, rect.center().y),
			egui::Vec2::splat(18.0),
		),
		tint,
	);
	ui.painter().text(
		egui::pos2(rect.left() + 40.0, rect.center().y),
		egui::Align2::LEFT_CENTER,
		&label,
		egui::FontId::new(15.0, design::medium_family(ui.ctx())),
		tint,
	);
	response
}

pub fn fixed_width<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
	let available = ui.available_rect_before_wrap();
	let width = available.width();
	let top_left = available.min;
	let mut child = ui.new_child(
		egui::UiBuilder::new()
			.id_salt("fixed-width")
			.max_rect(available)
			.layout(*ui.layout()),
	);
	child.set_width(width);
	let inner = add(&mut child);
	let height = child.min_rect().height();
	ui.advance_cursor_after_rect(egui::Rect::from_min_size(
		top_left,
		egui::vec2(width, height),
	));
	inner
}

fn toolbar_header(
	ui: &mut egui::Ui,
	title: &str,
	tone: Tone,
	icon: Option<icons::Icon>,
	dismissable: bool,
	toolbar: impl FnOnce(&mut egui::Ui),
) -> bool {
	let title = crate::i18n::translate_if_key(title);
	let colors = design::palette(ui);
	let mut close = false;
	egui::Frame::new()
		.inner_margin(egui::Margin {
			left: PAD as i8,
			right: PAD as i8 - 4,
			top: PAD as i8,
			bottom: 4,
		})
		.show(ui, |ui| {
			ui.set_width(ui.available_width());
			let width = ui.available_width();
			ui.allocate_ui_with_layout(
				egui::vec2(width, 38.0),
				egui::Layout::left_to_right(egui::Align::Center),
				|ui| {
					header_icon(ui, tone, icon, &colors);
					ui.add(
						egui::Label::new(
							design::semibold(ui, title, 19.0).color(colors.text_strong),
						)
						.wrap_mode(egui::TextWrapMode::Extend),
					);
					ui.separator();
					let toolbar_width =
						(ui.available_width() - if dismissable { 38.0 } else { 0.0 }).max(80.0);
					ui.allocate_ui_with_layout(
						egui::vec2(toolbar_width, 38.0),
						egui::Layout::left_to_right(egui::Align::Center),
						toolbar,
					);
					if dismissable {
						close = icons::button(
							ui,
							icons::Icon::Close,
							30.0,
							&crate::i18n::translate("dialog-header-close-dialog-esc"),
						)
						.clicked();
					}
				},
			);
		});
	ui.add_space(8.0);
	close
}

fn header_icon(ui: &mut egui::Ui, tone: Tone, icon: Option<icons::Icon>, colors: &design::Palette) {
	if tone == Tone::Danger {
		let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(32.0), egui::Sense::hover());
		ui.painter()
			.rect_filled(rect, 8, colors.danger.gamma_multiply(0.16));
		icons::paint(
			ui.painter(),
			icons::Icon::ShieldWarning,
			rect.shrink(7.0),
			colors.danger,
		);
		ui.add_space(4.0);
	}
	if let Some(icon) = icon.filter(|_| tone != Tone::Danger) {
		let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(30.0), egui::Sense::hover());
		icons::paint(ui.painter(), icon, rect.shrink(3.0), colors.muted);
		ui.add_space(6.0);
	}
}

fn header(
	ui: &mut egui::Ui,
	title: &str,
	subtitle: Option<&str>,
	tone: Tone,
	icon: Option<icons::Icon>,
	dismissable: bool,
) -> bool {
	let title = crate::i18n::translate_if_key(title);
	let subtitle = subtitle.map(crate::i18n::translate_if_key);
	let colors = design::palette(ui);
	let mut close = false;
	egui::Frame::new()
		.inner_margin(egui::Margin {
			left: PAD as i8,
			right: PAD as i8 - 4,
			top: PAD as i8,
			bottom: 4,
		})
		.show(ui, |ui| {
			ui.set_width(ui.available_width());
			ui.horizontal_top(|ui| {
				header_icon(ui, tone, icon, &colors);
				let text_width = (ui.available_width() - 34.0).max(1.0);
				ui.allocate_ui_with_layout(
					egui::vec2(text_width, 0.0),
					egui::Layout::top_down(egui::Align::Min),
					|ui| {
						ui.set_width(text_width);
						ui.spacing_mut().item_spacing.y = 3.0;
						ui.add(
							egui::Label::new(
								design::semibold(ui, title, 19.0).color(colors.text_strong),
							)
							.wrap(),
						);
						if let Some(subtitle) = subtitle {
							ui.add(
								egui::Label::new(
									RichText::new(subtitle).size(13.0).color(colors.muted),
								)
								.wrap(),
							);
						}
					},
				);
				if dismissable {
					ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
						close = icons::button(
							ui,
							icons::Icon::Close,
							30.0,
							&crate::i18n::translate("dialog-header-close-dialog-esc"),
						)
						.clicked();
					});
				}
			});
		});
	ui.add_space(8.0);
	close
}

pub struct Confirm {
	dialog: Dialog,
	message: String,
	confirm: String,
	cancel: String,
	tone: Tone,
	enabled: bool,
	note: Option<(Level, String)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
	Confirmed,
	Cancelled,
}

impl Confirm {
	pub fn new(
		id: impl std::hash::Hash + std::fmt::Debug,
		title: impl Into<String>,
		message: impl Into<String>,
	) -> Self {
		Self {
			dialog: Dialog::new(id, title).width(420.0),
			message: message.into(),
			confirm: "components-field-confirm".to_owned(),
			cancel: "dialog-module-cancel".to_owned(),
			tone: Tone::Neutral,
			enabled: true,
			note: None,
		}
	}
	pub fn confirm_label(mut self, label: impl Into<String>) -> Self {
		self.confirm = label.into();
		self
	}
	pub fn cancel_label(mut self, label: impl Into<String>) -> Self {
		self.cancel = label.into();
		self
	}
	pub fn danger(mut self) -> Self {
		self.tone = Tone::Danger;
		self.dialog = self.dialog.danger();
		self
	}
	pub fn enabled(mut self, enabled: bool) -> Self {
		self.enabled = enabled;
		self
	}
	pub fn note(mut self, level: Level, text: impl Into<String>) -> Self {
		self.note = Some((level, text.into()));
		self
	}
	pub fn show(self, ctx: &egui::Context) -> Option<Choice> {
		let Self {
			dialog,
			message,
			confirm,
			cancel,
			tone,
			enabled,
			note,
		} = self;
		let message = crate::i18n::translate_if_key(&message);
		let dialog_id = dialog.id;
		let mut choice = None;
		let response = dialog.show(ctx, |d| {
			d.content(|ui| {
				let colors = design::palette(ui);
				ui.add(
					egui::Label::new(RichText::new(&message).size(14.0).color(colors.text)).wrap(),
				);
				if let Some((level, text)) = &note {
					ui.add_space(12.0);
					notice(ui, *level, text);
				}
			});
			d.footer(|ui| {
				let kind = if tone == Tone::Danger {
					Action::Danger
				} else {
					Action::Primary
				};
				ui.add_enabled_ui(enabled, |ui| {
					if action(ui, &confirm, kind).clicked() {
						choice = Some(Choice::Confirmed);
					}
				});
				if action(ui, &cancel, Action::Neutral).clicked() {
					choice = Some(Choice::Cancelled);
				}
			});
		});
		if response.close {
			choice.get_or_insert(Choice::Cancelled);
		}
		enter_after_shown_frame(ctx, dialog_id, enabled, &mut choice);
		choice
	}
}

fn enter_after_shown_frame(
	ctx: &egui::Context,
	dialog_id: egui::Id,
	enabled: bool,
	choice: &mut Option<Choice>,
) {
	let key = dialog_id.with("shown-committed-frame");
	let frame = ctx.cumulative_frame_nr();
	let shown_committed_frame = ctx
		.data(|data| data.get_temp::<u64>(key))
		.is_some_and(|previous| previous + 1 == frame);
	if enabled
		&& shown_committed_frame
		&& choice.is_none()
		&& ctx.input_mut(|input| {
			let pressed = input.events.iter().any(|event| {
				matches!(
					event,
					egui::Event::Key {
						key: egui::Key::Enter,
						pressed: true,
						repeat: false,
						modifiers,
						..
					} if *modifiers == egui::Modifiers::NONE
				)
			});
			pressed && input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
		}) {
		*choice = Some(Choice::Confirmed);
	}
	if choice.is_some() {
		ctx.data_mut(|data| data.remove_temp::<u64>(key));
	} else if !ctx.will_discard() {
		ctx.data_mut(|data| data.insert_temp(key, frame));
	}
}
