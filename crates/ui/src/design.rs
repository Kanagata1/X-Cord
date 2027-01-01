use egui::{Color32, FontFamily, FontId, RichText, Stroke, epaint::FontColorTransferFunction};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

pub trait LazyHover {
	fn on_hover_text_with(self, text: impl FnOnce() -> String) -> Self;
}
impl LazyHover for egui::Response {
	fn on_hover_text_with(self, text: impl FnOnce() -> String) -> Self {
		self.on_hover_ui(|ui| {
			// Same layout as `on_hover_text`: keep dynamic tooltips from shrinking (egui #5167).
			ui.set_max_width(ui.spacing().tooltip_width);
			ui.label(text());
		})
	}
}

pub fn rail_name(response: &egui::Response, name: impl AsRef<str>) {
	let name = name.as_ref();
	if !name.is_empty() {
		rail_card(response, name, |_| {});
	}
}

pub fn rail_card(response: &egui::Response, name: &str, details: impl FnOnce(&mut egui::Ui)) {
	let dragging = response
		.ctx
		.input(|input| input.pointer.is_decidedly_dragging());
	// Its own id: the default `response.id.with("popup")` is the right-click menu's, and one
	// area cannot be a tooltip and a menu in the same frame.
	egui::Popup::from_response(response)
		.id(response.id.with("rail-card"))
		.kind(egui::PopupKind::Tooltip)
		.align(egui::RectAlign::RIGHT)
		.open(
			// The right-click menu replaces the card; both would cover the same spot.
			!dragging
				&& !response.context_menu_opened()
				&& (response.contains_pointer() || response.hovered() || response.has_focus()),
		)
		.gap(8.0)
		.width(200.0)
		.interactable(false)
		.show(|ui| {
			ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
			ui.label(semibold(ui, name, 14.0));
			details(ui);
		});
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Variant {
	#[default]
	Standard = 0,
	Eclipse = 1,
	Slate = 2,
	Nightfall = 3,
	Ember = 4,
	Verdant = 5,
	Afterglow = 6,
}
impl Variant {
	pub const ALL: [Variant; 7] = [
		Variant::Standard,
		Variant::Eclipse,
		Variant::Slate,
		Variant::Nightfall,
		Variant::Ember,
		Variant::Verdant,
		Variant::Afterglow,
	];
	pub fn label(self) -> &'static str {
		match self {
			Variant::Standard => "Nova",
			Variant::Eclipse => "Eclipse",
			Variant::Slate => "Slate",
			Variant::Nightfall => "Nightfall",
			Variant::Ember => "Ember",
			Variant::Verdant => "Verdant",
			Variant::Afterglow => "Afterglow",
		}
	}
	pub fn key(self) -> &'static str {
		match self {
			Variant::Standard => "standard",
			Variant::Eclipse => "eclipse",
			Variant::Slate => "slate",
			Variant::Nightfall => "nightfall",
			Variant::Ember => "ember",
			Variant::Verdant => "verdant",
			Variant::Afterglow => "afterglow",
		}
	}
	fn legacy_key(self) -> &'static str {
		match self {
			Variant::Standard => "standard",
			Variant::Eclipse => "onyx",
			Variant::Slate => "ash",
			Variant::Nightfall => "midnight-blurple",
			Variant::Ember => "crimson-moon",
			Variant::Verdant => "forest",
			Variant::Afterglow => "sunset",
		}
	}
	pub fn from_key(key: &str) -> Option<Variant> {
		Variant::ALL
			.into_iter()
			.find(|v| v.key() == key || v.legacy_key() == key)
	}
	fn from_u8(value: u8) -> Variant {
		Variant::ALL
			.into_iter()
			.find(|v| *v as u8 == value)
			.unwrap_or_default()
	}
}
static VARIANT: AtomicU8 = AtomicU8::new(0);
static PRIMARY_COLOR: AtomicU32 = AtomicU32::new(0);
static MINIMIZE_AVAILABLE: AtomicBool = AtomicBool::new(true);

pub fn set_minimize_available(available: bool) {
	MINIMIZE_AVAILABLE.store(available, Ordering::Relaxed);
}

pub fn primary_color() -> Option<[u8; 3]> {
	let value = PRIMARY_COLOR.load(Ordering::Relaxed);
	(value != 0).then_some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}
pub fn set_primary_color(primary: Option<[u8; 3]>) {
	// The high byte distinguishes custom black from the default accent.
	PRIMARY_COLOR.store(
		primary.map_or(0, |[r, g, b]| u32::from_be_bytes([1, r, g, b])),
		Ordering::Relaxed,
	);
}
pub fn color_edit(ui: &mut egui::Ui, color: &mut [u8; 3]) -> egui::Response {
	let swatch = ui.color_edit_button_srgb(color);
	swatch | hex_edit(ui, color)
}
pub fn hex_edit(ui: &mut egui::Ui, color: &mut [u8; 3]) -> egui::Response {
	let mut value = u32::from_be_bytes([0, color[0], color[1], color[2]]);
	let hex = ui
		.add(
			egui::DragValue::new(&mut value)
				.clip_text(true)
				.range(0..=0xFFFFFF)
				.hexadecimal(6, false, true)
				.prefix("#")
				.custom_parser(|text| parse_hex_color(text).map(f64::from))
				.update_while_editing(false),
		)
		.on_hover_text(crate::i18n::translate(
			"design-color-edit-hex-color-rrggbb-click-to-type-or-paste",
		));
	if hex.changed() {
		let [_, r, g, b] = value.to_be_bytes();
		*color = [r, g, b];
	}
	hex
}
fn parse_hex_color(text: &str) -> Option<u32> {
	let text = text.trim();
	let text = text.strip_prefix('#').unwrap_or(text);
	if text.len() != 6 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
		return None;
	}
	u32::from_str_radix(text, 16).ok()
}
pub fn variant() -> Variant {
	Variant::from_u8(VARIANT.load(Ordering::Relaxed))
}
pub fn set_variant(variant: Variant) {
	VARIANT.store(variant as u8, Ordering::Relaxed);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Palette {
	pub base: Color32,
	pub sidebar: Color32,
	pub chat: Color32,
	pub raised: Color32,
	pub hover: Color32,
	pub selected: Color32,
	pub border: Color32,
	pub text_strong: Color32,
	pub text: Color32,
	pub muted: Color32,
	pub link: Color32,
	pub accent: Color32,
	pub accent_text: Color32,
	pub positive: Color32,
	pub warning: Color32,
	pub danger: Color32,
	pub mention_bg: Color32,
	pub mention_text: Color32,
	pub backdrop: Option<[Color32; 2]>,
	pub canvas: Color32,
	pub surface: Color32,
}
const DARK_DANGER: Color32 = rgb(0xef5561);
const BADGE_RED: Color32 = rgb(0xd22d39);
impl Palette {
	pub fn badge_fill(&self) -> Color32 {
		if self.danger == DARK_DANGER {
			BADGE_RED
		} else {
			self.danger
		}
	}
}
const fn rgb(value: u32) -> Color32 {
	Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}
const fn rgba(value: u32, alpha: u8) -> Color32 {
	Color32::from_rgba_premultiplied(
		((value >> 16) as u8 as u32 * alpha as u32 / 255) as u8,
		((value >> 8) as u8 as u32 * alpha as u32 / 255) as u8,
		(value as u8 as u32 * alpha as u32 / 255) as u8,
		alpha,
	)
}
pub const DEFAULT_PRIMARY_RGB: u32 = 0x6c5ce7;
pub const DEFAULT_PRIMARY_COLOR: [u8; 3] = [
	(DEFAULT_PRIMARY_RGB >> 16) as u8,
	(DEFAULT_PRIMARY_RGB >> 8) as u8,
	DEFAULT_PRIMARY_RGB as u8,
];
const PRIMARY: Color32 = Color32::from_rgb(
	DEFAULT_PRIMARY_COLOR[0],
	DEFAULT_PRIMARY_COLOR[1],
	DEFAULT_PRIMARY_COLOR[2],
);
const MENTION_BG: Color32 = rgba(DEFAULT_PRIMARY_RGB, 76);
fn dark_common(
	base: Color32,
	sidebar: Color32,
	chat: Color32,
	raised: Color32,
	hover: Color32,
	selected: Color32,
	border: Color32,
) -> Palette {
	Palette {
		base,
		sidebar,
		chat,
		raised,
		hover,
		selected,
		border,
		text_strong: rgb(0xededef),
		text: rgb(0xcfcfd4),
		muted: rgb(0x94949c),
		link: rgb(0x54abff),
		accent: PRIMARY,
		accent_text: Color32::WHITE,
		positive: rgb(0x2fb87a),
		warning: rgb(0xe8a33d),
		danger: DARK_DANGER,
		mention_bg: MENTION_BG,
		mention_text: rgb(0xbcd9ff),
		backdrop: None,
		canvas: chat,
		surface: sidebar,
	}
}
fn light_common(
	base: Color32,
	sidebar: Color32,
	chat: Color32,
	raised: Color32,
	hover: Color32,
	selected: Color32,
	border: Color32,
) -> Palette {
	Palette {
		base,
		sidebar,
		chat,
		raised,
		hover,
		selected,
		border,
		text_strong: rgb(0x0f0f11),
		text: rgb(0x2f2f34),
		muted: rgb(0x62626a),
		link: rgb(0x0b63d6),
		accent: PRIMARY,
		accent_text: Color32::WHITE,
		positive: rgb(0x1c9c63),
		warning: rgb(0xc8860f),
		danger: rgb(0xd23742),
		mention_bg: MENTION_BG,
		mention_text: rgb(0x14508f),
		backdrop: None,
		canvas: chat,
		surface: sidebar,
	}
}
fn gradient(stops: [u32; 2], border: u32) -> Palette {
	let mut p = dark_common(
		Color32::from_black_alpha(140),
		Color32::from_black_alpha(90),
		Color32::from_black_alpha(90),
		Color32::from_black_alpha(120),
		Color32::from_white_alpha(18),
		Color32::from_white_alpha(34),
		rgb(border),
	);
	p.text = rgb(0xe6eaf2);
	p.muted = rgb(0xafb6c4);
	p.backdrop = Some([rgb(stops[0]), rgb(stops[1])]);
	p
}
fn light_gradient(stops: [u32; 2], border: u32) -> Palette {
	let mut p = light_common(
		Color32::from_white_alpha(90),
		Color32::from_white_alpha(140),
		Color32::from_white_alpha(180),
		Color32::from_white_alpha(120),
		Color32::from_black_alpha(14),
		Color32::from_black_alpha(28),
		rgb(border),
	);
	p.text = rgb(0x26262c);
	p.muted = rgb(0x4b4b56);
	p.link = rgb(0x0a55ba);
	p.positive = rgb(0x147a4c);
	p.warning = rgb(0x935c00);
	p.danger = rgb(0xbd2531);
	p.backdrop = Some([rgb(stops[0]), rgb(stops[1])]);
	p
}
pub fn builtin_colors(dark: bool, variant: Variant) -> Palette {
	let palette = match variant {
		Variant::Standard if dark => dark_common(
			rgb(0x0e0e10),
			rgb(0x141416),
			rgb(0x18181b),
			rgb(0x202023),
			rgb(0x242427),
			rgb(0x2e2e32),
			rgb(0x27272a),
		),
		Variant::Standard => light_common(
			rgb(0xe4e4e7),
			rgb(0xf2f2f4),
			rgb(0xfcfcfc),
			rgb(0xebebee),
			rgb(0xe8e8eb),
			rgb(0xdadade),
			rgb(0xe0e0e4),
		),
		Variant::Eclipse if dark => dark_common(
			Color32::BLACK,
			rgb(0x070708),
			rgb(0x070708),
			rgb(0x141416),
			rgb(0x17171a),
			rgb(0x222226),
			rgb(0x1c1c20),
		),
		Variant::Eclipse => light_common(
			rgb(0xf4f4f6),
			rgb(0xf8f8fa),
			rgb(0xfcfcfc),
			rgb(0xf0f0f2),
			rgb(0xefeff1),
			rgb(0xe2e2e6),
			rgb(0xe4e4e8),
		),
		Variant::Slate if dark => dark_common(
			rgb(0x1b1f2a),
			rgb(0x262b38),
			rgb(0x2c3140),
			rgb(0x343a4b),
			rgb(0x313747),
			rgb(0x3d4456),
			rgb(0x3a4152),
		),
		Variant::Slate => Palette {
			text_strong: rgb(0x10151f),
			text: rgb(0x28303f),
			muted: rgb(0x535d70),
			..light_common(
				rgb(0xd5dbe6),
				rgb(0xe6eaf1),
				rgb(0xf4f6fa),
				rgb(0xe1e6ef),
				rgb(0xdce2ec),
				rgb(0xccd4e1),
				rgb(0xd2d9e5),
			)
		},
		Variant::Nightfall if dark => gradient([0x35519f, 0x1b1440], 0x2f3451),
		Variant::Nightfall => light_gradient([0x9db4f7, 0xd3c4f5], 0xc9cfe8),
		Variant::Ember if dark => gradient([0x8c2340, 0x140609], 0x41262e),
		Variant::Ember => light_gradient([0xf7a3b1, 0xf5dccb], 0xe8cccd),
		Variant::Verdant if dark => gradient([0x2b6350, 0x081a15], 0x283934),
		Variant::Verdant => light_gradient([0x93d4b9, 0xd9eccf], 0xc3dccf),
		Variant::Afterglow if dark => gradient([0xd9663c, 0x35205e], 0x5b3b40),
		Variant::Afterglow => light_gradient([0xffb58a, 0xcbb2ee], 0xe6cdd0),
	};
	customize(palette, primary_color())
}
#[derive(Clone, Copy)]
struct ExtensionPalette {
	colors: [Option<Color32>; 18],
	backdrop: Option<[Color32; 2]>,
	background: Option<extensions::Background>,
}
thread_local! {
	static EXTENSION_THEME: std::cell::Cell<Option<[ExtensionPalette; 2]>> = const { std::cell::Cell::new(None) };
	static EXTENSION_STYLE: std::cell::Cell<extensions::ThemeStyle> = std::cell::Cell::new(extensions::ThemeStyle::default());
	static WINDOW_EFFECTS: std::cell::Cell<(bool, u8, u8)> = const { std::cell::Cell::new((false, 15, 50)) };
	static BACKGROUND_IMAGE: std::cell::RefCell<Option<(std::sync::Arc<egui::ColorImage>, egui::TextureHandle)>> = const { std::cell::RefCell::new(None) };
}

pub fn set_window_effects(enabled: bool, transparency: u8, blur: u8) {
	WINDOW_EFFECTS.set((enabled, transparency.min(100), blur.min(100)));
}

pub fn default_window_effects() -> (bool, u8, u8) {
	WINDOW_EFFECTS.get()
}

pub fn icon_scale() -> f32 {
	f32::from(EXTENSION_STYLE.get().icon_size.unwrap_or(20)) / 20.0
}

pub fn window_effects() -> (bool, u8, u8) {
	let defaults = default_window_effects();
	if !defaults.0 {
		return defaults;
	}
	let style = EXTENSION_STYLE.get();
	(
		defaults.0 && style.transparency_blur.unwrap_or(true),
		style.transparency.unwrap_or(defaults.1),
		style.blur.unwrap_or(defaults.2),
	)
}
const THEME_FIELDS: [&str; 18] = [
	"base",
	"sidebar",
	"chat",
	"raised",
	"hover",
	"selected",
	"border",
	"text_strong",
	"text",
	"muted",
	"link",
	"accent",
	"accent_text",
	"positive",
	"warning",
	"danger",
	"mention_bg",
	"mention_text",
];
fn extension_palette(theme: &extensions::ThemePalette) -> Option<ExtensionPalette> {
	let color = |text: &str| {
		extensions::parse_color(text)
			.ok()
			.map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a))
	};
	let mut colors = [None; 18];
	for (name, value) in &theme.colors {
		let index = THEME_FIELDS.iter().position(|field| *field == name)?;
		colors[index] = Some(color(value)?);
	}
	let backdrop = match &theme.backdrop {
		Some([a, b]) => Some([color(a)?, color(b)?]),
		None => None,
	};
	Some(ExtensionPalette {
		colors,
		backdrop,
		background: theme.background,
	})
}
pub fn set_extension_theme(theme: Option<&extensions::Theme>) {
	let theme = theme.filter(|theme| theme.validate().is_ok());
	let palettes = theme.and_then(|theme| {
		Some([
			extension_palette(&theme.light)?,
			extension_palette(&theme.dark)?,
		])
	});
	EXTENSION_THEME.set(palettes);
	EXTENSION_STYLE.set(theme.map_or_else(extensions::ThemeStyle::default, |theme| theme.style));
	if theme.is_none() {
		BACKGROUND_IMAGE.with(|image| *image.borrow_mut() = None);
	}
}

pub fn set_background_image(ctx: &egui::Context, image: Option<std::sync::Arc<egui::ColorImage>>) {
	BACKGROUND_IMAGE.with(|current| {
		let mut current = current.borrow_mut();
		if let Some(image) = image {
			if image
				.resolution()
				.iter()
				.any(|side| *side > ctx.input(|input| input.max_texture_side))
			{
				*current = None;
				return;
			}
			if current
				.as_ref()
				.is_some_and(|(old, _)| std::sync::Arc::ptr_eq(old, &image))
			{
				return;
			}
			let texture = ctx.load_texture(
				"theme-background",
				image.clone(),
				egui::TextureOptions::LINEAR,
			);
			*current = Some((image, texture));
		} else {
			*current = None;
		}
	});
}

pub fn has_window_background(ui: &egui::Ui) -> bool {
	BACKGROUND_IMAGE.with(|image| image.borrow().is_some())
		&& EXTENSION_THEME.get().is_some_and(|palettes| {
			palettes[usize::from(ui.visuals().dark_mode)]
				.background
				.unwrap_or_default()
				.target
				== extensions::BackgroundTarget::Window
		})
}

#[derive(Clone, Copy)]
pub enum ImageSection {
	TopBar,
	ServerList,
	ChannelList,
	MessageList,
	MemberList,
	Composer,
}

pub fn section_surface(ui: &egui::Ui, color: Color32, section: ImageSection) -> Color32 {
	let (enabled, transparency, _) = window_effects();
	if !has_window_background(ui) {
		return color;
	}
	let Some(sections) = EXTENSION_THEME.get().and_then(|palettes| {
		palettes[usize::from(ui.visuals().dark_mode)]
			.background?
			.sections
	}) else {
		return color;
	};
	let mut opacity = match section {
		ImageSection::TopBar => sections.top_bar,
		ImageSection::ServerList => sections.server_list,
		ImageSection::ChannelList => sections.channel_list,
		ImageSection::MessageList => sections.message_list,
		ImageSection::MemberList => sections.member_list,
		ImageSection::Composer => sections.composer,
	};
	if enabled {
		opacity = (u16::from(opacity) * u16::from(100 - transparency) / 100) as u8;
	}
	let [r, g, b, _] = color.to_srgba_unmultiplied();
	Color32::from_rgba_unmultiplied(r, g, b, (u16::from(opacity) * 255 / 100) as u8)
}

#[derive(Clone, Copy)]
pub(crate) struct ConversationBackdrop {
	window: egui::Rect,
	stops: [Color32; 2],
}

impl ConversationBackdrop {
	pub fn of(ui: &egui::Ui) -> Option<Self> {
		if BACKGROUND_IMAGE.with(|image| image.borrow().is_some()) {
			return None;
		}
		let palette = window_palette(ui);
		let stops = match palette.backdrop {
			_ if palette.chat.a() == 255 => [palette.chat; 2],
			Some(stops) if ui.layer_id() == egui::LayerId::background() => {
				stops.map(|stop| stop.blend(palette.chat))
			}
			_ => return None,
		};
		stops.iter().all(|stop| stop.a() == 255).then_some(Self {
			window: ui.ctx().content_rect(),
			stops,
		})
	}

	pub fn flat(color: Color32) -> Self {
		Self {
			window: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(1.0)),
			stops: [color; 2],
		}
	}

	pub fn at(self, point: egui::Pos2) -> Color32 {
		let across = (point - self.window.min) / self.window.size();
		mix(
			self.stops[0],
			self.stops[1],
			((across.x + across.y) * 0.5).clamp(0.0, 1.0),
		)
	}
}

pub fn chat_alpha(ui: &egui::Ui) -> u8 {
	section_surface(ui, window_palette(ui).chat, ImageSection::MessageList).a()
}

pub fn message_card_fill(ui: &egui::Ui, color: Color32) -> Color32 {
	let alpha = chat_alpha(ui);
	let dark = ui.visuals().dark_mode;
	if alpha == 255 {
		return card_lift(dark, color);
	}
	let [r, g, b, _] = color.to_srgba_unmultiplied();
	let tone = if dark {
		mix(Color32::from_rgb(r, g, b), Color32::WHITE, 0.55)
	} else {
		Color32::from_rgb(r, g, b)
	};
	tone.gamma_multiply(f32::from(16 + u16::from(alpha) * 8 / 255) / 255.0)
}

fn card_lift(dark: bool, color: Color32) -> Color32 {
	if dark {
		mix(color, Color32::WHITE, 0.03)
	} else {
		mix(color, Color32::BLACK, 0.015)
	}
}

pub fn opaque_card_fill(ui: &egui::Ui, color: Color32) -> Color32 {
	card_lift(ui.visuals().dark_mode, color)
}

pub fn message_card_stroke(ui: &egui::Ui) -> Stroke {
	if chat_alpha(ui) == 255 {
		Stroke::new(1.0, palette(ui).border)
	} else {
		hairline(ui)
	}
}

#[derive(Clone, Copy)]
pub(crate) enum MessageCardSurface {
	Opaque,
	Conversation,
}

impl MessageCardSurface {
	pub(crate) fn fill(self, ui: &egui::Ui, color: Color32) -> Color32 {
		match self {
			Self::Opaque => color,
			Self::Conversation => message_card_fill(ui, color),
		}
	}
}

pub const GLASS_OFF: u8 = 16;
pub const LEGACY_GLASS: u8 = 32;
pub(crate) fn matte() -> bool { EXTENSION_THEME.get().is_none() && !built_in_glass() }
pub(crate) fn built_in_glass() -> bool {
	EXTENSION_THEME.get().is_none() && GLASS_DISABLED.get() & (LEGACY_GLASS|GLASS_OFF) == LEGACY_GLASS
}
pub(crate) fn liquid(_ui: &egui::Ui) -> bool { built_in_glass() }
pub(crate) fn glass_edge(ui: &egui::Ui) -> Color32 {
	if ui.visuals().dark_mode { Color32::from_white_alpha(96) } else { Color32::from_rgba_unmultiplied(44,55,104,97) }
}
pub fn glass(ui: &egui::Ui, color: Color32) -> (Color32, Stroke) {
	if liquid(ui) {
		let shade = if ui.visuals().dark_mode { mix(color.to_opaque(), rgb(0x10162e), 0.63) } else { mix(color.to_opaque(), rgb(0xe4eaff), 0.60) };
		let density = f32::from(STYLE_GLASS.get().unwrap_or(GLASS_DEFAULT)[10])/160.0;
		return (shade.gamma_multiply(density.min(1.0)), Stroke::new(1.0, glass_edge(ui)));
	}
	let behind = u16::from(chat_alpha(ui));
	if behind == 255 {
		return (color, Stroke::NONE);
	}
	let alpha = behind + (255 - behind) * 9 / 20;
	let [r, g, b, _] = color.to_srgba_unmultiplied();
	(
		Color32::from_rgba_unmultiplied(r, g, b, alpha as u8),
		hairline(ui),
	)
}

fn hairline(ui: &egui::Ui) -> Stroke {
	Stroke::new(
		1.0,
		if ui.visuals().dark_mode {
			Color32::from_white_alpha(18)
		} else {
			Color32::from_black_alpha(18)
		},
	)
}

pub fn glass_frame(ui: &egui::Ui, color: Color32, margin: egui::Margin) -> egui::Frame {
	let (fill, _) = glass(ui, color);
	// Messages run right up to the composer, so it is outlined over opaque chat too.
	let edge = if liquid(ui) { Stroke::new(1.0, glass_edge(ui)) } else { hairline(ui) };
	let inset = edge.width as i8;
	egui::Frame::new()
		.fill(fill)
		.stroke(edge)
		.inner_margin(egui::Margin {
			left: margin.left - inset,
			right: margin.right - inset,
			top: margin.top - inset,
			bottom: margin.bottom - inset,
		})
}

pub fn layered_sections(ui: &egui::Ui) -> bool {
	has_window_background(ui) || window_palette(ui).base.a() < 255
}

pub fn paint_left_rounded_surface(
	painter: &egui::Painter,
	rect: egui::Rect,
	radius: f32,
	fill: Color32,
	notch: Color32,
) {
	painter.add(egui::Shape::mesh(left_rounded_mesh(
		rect,
		radius,
		painter.pixels_per_point(),
		fill,
		notch,
	)));
}

fn left_rounded_mesh(
	rect: egui::Rect,
	radius: f32,
	pixels_per_point: f32,
	fill: Color32,
	notch: Color32,
) -> egui::Mesh {
	const STEPS: u32 = 8;
	let radius = radius.min(rect.width()).min(rect.height() / 2.0);
	let half_feather = 0.5 / pixels_per_point;
	let mut mesh = egui::Mesh::default();
	let mut quad = |min: egui::Pos2, max: egui::Pos2| {
		if min.x < max.x && min.y < max.y {
			mesh.add_colored_rect(egui::Rect::from_min_max(min, max), fill);
		}
	};
	quad(
		rect.left_top() + egui::vec2(radius, 0.0),
		rect.right_bottom(),
	);
	quad(
		rect.left_top() + egui::vec2(0.0, radius),
		egui::pos2(rect.left() + radius, rect.bottom() - radius),
	);
	for (corner, inward) in [
		(rect.left_top(), egui::vec2(1.0, 1.0)),
		(rect.left_bottom(), egui::vec2(1.0, -1.0)),
	] {
		let center = corner + inward * radius;
		// Keeps the curve's outer feather edge inside the corner square.
		let clamp = |point: egui::Pos2| {
			let offset = (point - corner) * inward;
			corner + egui::vec2(offset.x.max(0.0), offset.y.max(0.0)) * inward
		};
		let first = mesh.vertices.len() as u32;
		mesh.colored_vertex(corner, notch);
		mesh.colored_vertex(center, fill);
		for step in 0..=STEPS {
			let angle = std::f32::consts::FRAC_PI_2 * step as f32 / STEPS as f32;
			// Unit vector from the curve towards its centre.
			let toward = egui::vec2(inward.x * angle.cos(), inward.y * angle.sin());
			let point = center - toward * radius;
			mesh.colored_vertex(clamp(point - toward * half_feather), notch);
			mesh.colored_vertex(point + toward * half_feather, fill);
			if step > 0 {
				let outer = first + 2 + 2 * step;
				let (previous_outer, previous_inner, inner) = (outer - 2, outer - 1, outer + 1);
				mesh.add_triangle(first, previous_outer, outer);
				mesh.add_triangle(previous_outer, previous_inner, inner);
				mesh.add_triangle(previous_outer, inner, outer);
				mesh.add_triangle(first + 1, previous_inner, inner);
			}
		}
	}
	mesh
}

pub const SEAM: f32 = 8.0;

pub fn paint_seam(ui: &egui::Ui, gap: egui::Rect) {
	const STEPS: u32 = 8;
	const RADIUS: f32 = 8.0;
	let color = section_surface(ui, window_palette(ui).base, ImageSection::TopBar);
	let mut mesh = egui::Mesh::default();
	mesh.add_colored_rect(gap, color);
	// Over a window image every section keeps one square coat.
	if !has_window_background(ui) {
		let half_feather = 0.5 / ui.ctx().pixels_per_point();
		for (corner, inward) in [
			(gap.right_top(), egui::vec2(1.0, 1.0)),
			(gap.right_bottom(), egui::vec2(1.0, -1.0)),
			(gap.left_top(), egui::vec2(-1.0, 1.0)),
			(gap.left_bottom(), egui::vec2(-1.0, -1.0)),
		] {
			let center = corner + inward * RADIUS;
			let first = mesh.vertices.len() as u32;
			mesh.colored_vertex(corner, color);
			for step in 0..=STEPS {
				let angle = std::f32::consts::FRAC_PI_2 * step as f32 / STEPS as f32;
				let toward = egui::vec2(inward.x * angle.cos(), inward.y * angle.sin());
				let point = center - toward * RADIUS;
				mesh.colored_vertex(point - toward * half_feather, color);
				mesh.colored_vertex(point + toward * half_feather, Color32::TRANSPARENT);
				if step > 0 {
					let outer = first + 1 + 2 * step;
					mesh.add_triangle(first, outer - 2, outer);
					mesh.add_triangle(outer - 2, outer - 1, outer + 1);
					mesh.add_triangle(outer - 2, outer + 1, outer);
				}
			}
		}
	}
	ui.painter().add(egui::Shape::mesh(mesh));
}

pub fn account_card_surface(ui: &egui::Ui) -> (Color32, Stroke) {
	if layered_sections(ui) {
		(Color32::TRANSPARENT, hairline(ui))
	} else {
		(palette(ui).raised, hairline(ui))
	}
}

pub fn has_section_background(ui: &egui::Ui) -> bool {
	has_window_background(ui)
		&& EXTENSION_THEME.get().is_some_and(|palettes| {
			palettes[usize::from(ui.visuals().dark_mode)]
				.background
				.is_some_and(|background| background.sections.is_some())
		})
}

pub fn row_highlight(ui: &egui::Ui, color: Color32, strength: f32) -> Color32 {
	if has_section_background(ui) {
		let [r, g, b, _] = color.to_srgba_unmultiplied();
		Color32::from_rgba_unmultiplied(r, g, b, 48)
	} else {
		color.gamma_multiply(strength)
	}
}

pub fn paint_chat_background(ui: &egui::Ui, rect: egui::Rect) {
	let background = EXTENSION_THEME
		.get()
		.and_then(|palettes| palettes[usize::from(ui.visuals().dark_mode)].background)
		.unwrap_or_default();
	if background.target != extensions::BackgroundTarget::Chat {
		return;
	}
	BACKGROUND_IMAGE.with(|image| {
		if let Some((_, texture)) = image.borrow().as_ref() {
			paint_background_image(
				ui.painter(),
				rect,
				texture,
				translucent_background(background),
			);
		}
	});
}

// Only app backgrounds follow desktop transparency; editor thumbnails stay unchanged.
fn translucent_background(mut background: extensions::Background) -> extensions::Background {
	let (enabled, transparency, _) = window_effects();
	if enabled {
		background.opacity =
			(u16::from(background.opacity) * u16::from(100 - transparency) / 100) as u8;
	}
	background
}

pub fn paint_background_image(
	painter: &egui::Painter,
	rect: egui::Rect,
	texture: &egui::TextureHandle,
	background: extensions::Background,
) {
	if rect.width() <= 0.0 || rect.height() <= 0.0 || background.opacity == 0 {
		return;
	}
	let size = texture.resolution_vec2();
	let ratio = rect.size() / size;
	let scale = match background.fit {
		extensions::BackgroundFit::Cover => ratio.x.max(ratio.y),
		extensions::BackgroundFit::Contain => ratio.x.min(ratio.y),
	};
	let image_rect = egui::Rect::from_center_size(rect.center(), size * scale);
	painter
		.with_clip_rect(rect.intersect(painter.clip_rect()))
		.image(
			texture.id(),
			image_rect,
			egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
			Color32::from_white_alpha((u16::from(background.opacity) * 255 / 100) as u8),
		);
}
fn recolor(mut palette: Palette, theme: ExtensionPalette) -> Palette {
	for (destination, color) in [
		&mut palette.base,
		&mut palette.sidebar,
		&mut palette.chat,
		&mut palette.raised,
		&mut palette.hover,
		&mut palette.selected,
		&mut palette.border,
		&mut palette.text_strong,
		&mut palette.text,
		&mut palette.muted,
		&mut palette.link,
		&mut palette.accent,
		&mut palette.accent_text,
		&mut palette.positive,
		&mut palette.warning,
		&mut palette.danger,
		&mut palette.mention_bg,
		&mut palette.mention_text,
	]
	.into_iter()
	.zip(theme.colors)
	{
		if let Some(color) = color {
			*destination = color;
		}
	}
	palette.backdrop = theme.backdrop;
	palette.canvas = palette.chat;
	palette.surface = palette.sidebar;
	palette
}
const ACCENT_FIELD: usize = 11;
pub fn theme_sets_accent(dark: bool) -> bool {
	EXTENSION_THEME
		.get()
		.is_some_and(|palettes| palettes[usize::from(dark)].colors[ACCENT_FIELD].is_some())
}
fn resolved_colors(dark: bool, variant: Variant) -> Palette {
	let mut palette = builtin_colors(dark, variant);
	let mut themed_accent = false;
	if let Some(palettes) = EXTENSION_THEME.get() {
		let theme = palettes[usize::from(dark)];
		themed_accent = theme.colors[ACCENT_FIELD].is_some();
		palette = recolor(palette, theme);
	}
	if themed_accent {
		palette
	} else {
		customize(palette, primary_color())
	}
}
pub fn colors(dark: bool, variant: Variant) -> Palette {
	let mut palette = resolved_colors(dark, variant);
    if matte() && variant==Variant::Standard {
        palette = control_colors(dark,variant);
        palette.canvas=palette.chat;
        palette.surface=palette.sidebar;
    }
    if built_in_glass() {
		let tones = glass_tones(dark, variant);
		palette.backdrop = Some(tones);
		let controls = control_colors(dark, variant);
		palette.text = controls.text;
		palette.text_strong = controls.text_strong;
		palette.muted = controls.muted;
		palette.raised = controls.raised;
		palette.base = controls.base;
		palette.sidebar = controls.sidebar;
		palette.chat = controls.chat;
		palette.surface = controls.surface;
		palette.canvas = controls.base;
		for surface in [
			&mut palette.base,
			&mut palette.sidebar,
			&mut palette.chat,
			&mut palette.raised,
			&mut palette.canvas,
			&mut palette.surface,
		] {
			let [r, g, b, _] = surface.to_srgba_unmultiplied();
			let a = STYLE_GLASS.get().unwrap_or(GLASS_DEFAULT)[10];
			let tint = optics();
			let glass = mix(Color32::from_rgb(r,g,b),glass_hsv(&tint[8..11]),0.12);
			*surface = glass.gamma_multiply(f32::from(a)/255.0);
		}
	}
	let (enabled, transparency, _) = window_effects();
	if enabled && transparency > 0 {
		let alpha = 100 - u16::from(transparency);
		for surface in [
			&mut palette.base,
			&mut palette.sidebar,
			&mut palette.chat,
			&mut palette.raised,
			&mut palette.canvas,
			&mut palette.surface,
		] {
			let [r, g, b, a] = surface.to_srgba_unmultiplied();
			*surface = Color32::from_rgba_unmultiplied(r, g, b, (u16::from(a) * alpha / 100) as u8);
		}
		palette.backdrop = palette.backdrop.map(|stops| {
			stops.map(|color| {
				let [r, g, b, a] = color.to_srgba_unmultiplied();
				Color32::from_rgba_unmultiplied(r, g, b, (u16::from(a) * alpha / 100) as u8)
			})
		});
	}
	palette
}

fn customize(mut palette: Palette, primary: Option<[u8; 3]>) -> Palette {
	if let Some([r, g, b]) = primary {
		palette.accent = Color32::from_rgb(r, g, b);
		palette.accent_text = if contrast(Color32::WHITE, palette.accent) >= 4.5 {
			Color32::WHITE
		} else {
			Color32::BLACK
		};
		// Mention pills tint with the user's accent too, not just the default house colour.
		palette.mention_bg = palette.accent.gamma_multiply(76.0 / 255.0);
		palette.mention_text = readable_tint(palette.accent, palette.chat);
	}
	palette
}
pub(crate) fn readable_tint(base: Color32, background: Color32) -> Color32 {
	let light = base.lerp_to_gamma(Color32::WHITE, 0.55);
	let dark = base.lerp_to_gamma(Color32::BLACK, 0.45);
	if contrast(light, background) >= contrast(dark, background) {
		light
	} else {
		dark
	}
}
pub fn accent_text_on_raised(ui: &egui::Ui) -> Color32 {
	let p = palette(ui);
	let surface = if crate::settings_page::active() {
		p.chat
	} else {
		p.raised
	};
	readable_tint(p.accent, surface)
}
pub(crate) fn theme_preview_palette(ui: &egui::Ui, theme: &extensions::Theme) -> Palette {
	let base = builtin_colors(ui.visuals().dark_mode, variant());
	let theme = if ui.visuals().dark_mode {
		&theme.dark
	} else {
		&theme.light
	};
	match extension_palette(theme) {
		Some(overrides) if overrides.colors[ACCENT_FIELD].is_some() => {
			opaque_surfaces(recolor(base, overrides))
		}
		Some(overrides) => opaque_surfaces(customize(recolor(base, overrides), primary_color())),
		None => opaque_surfaces(customize(base, primary_color())),
	}
}
pub fn palette(ui: &egui::Ui) -> Palette {
	let mut palette = control_colors(ui.visuals().dark_mode, variant());
	if desktop_shows_through(ui) {
		// An opaque line reads as a solid bar across the desktop behind it.
		palette.border = hairline(ui).color;
	}
	palette
}
fn desktop_shows_through(ui: &egui::Ui) -> bool {
	let (enabled, transparency, _) = window_effects();
	enabled && transparency > 0 && ui.layer_id() == egui::LayerId::background()
}
pub fn frost_controls(ui: &mut egui::Ui) {
	if !desktop_shows_through(ui) {
		return;
	}
	let (fill, edge) = glass(ui, palette(ui).raised);
	let visuals = ui.visuals_mut();
	visuals.extreme_bg_color = fill;
	visuals.text_edit_bg_color = Some(fill);
	visuals.widgets.inactive.bg_fill = fill;
	visuals.widgets.inactive.weak_bg_fill = fill;
	visuals.widgets.noninteractive.bg_stroke = edge;
}
pub fn resize_line_edge(ui: &egui::Ui) -> (Stroke, Stroke) {
	let overlay = if ui.visuals().dark_mode {
		Color32::from_white_alpha(26)
	} else {
		Color32::from_black_alpha(26)
	};
	(Stroke::NONE, Stroke::new(1.0, overlay))
}
pub fn palette_for(ctx: &egui::Context) -> Palette {
	control_colors(ctx.theme() == egui::Theme::Dark, variant())
}
pub const STAGE_TEXT: Color32 = Color32::from_rgb(0xdb, 0xde, 0xe1);
pub const STAGE_MUTED: Color32 = Color32::from_rgb(0xb0, 0xb1, 0xb7);

pub fn stage_fill_color(ui: &egui::Ui) -> Color32 {
	let pal = palette(ui);
	stage_fill_for(pal.chat.to_opaque(), stage_backdrop(ui, &pal))
}
fn stage_backdrop(ui: &egui::Ui, pal: &Palette) -> Color32 {
	let dark = ui.visuals().dark_mode;
	let (enabled, transparency, _) = window_effects();
	let may_show_through = (enabled && transparency > 0) || has_background_image(dark);
	stage_backdrop_palette(pal, may_show_through)
}
fn has_background_image(dark: bool) -> bool {
	BACKGROUND_IMAGE.with(|image| image.borrow().is_some())
		&& EXTENSION_THEME.get().is_some_and(|palettes| {
			palettes[usize::from(dark)]
				.background
				.is_some_and(|background| {
					background.opacity > 0
						&& background.target == extensions::BackgroundTarget::Window
				})
		})
}
fn stage_backdrop_palette(pal: &Palette, may_show_through: bool) -> Color32 {
	if may_show_through {
		// An image or the desktop can be brighter than any theme token.
		return Color32::WHITE;
	}
	// The stage sits on the painted chat surface, which may be brighter than the
	// gradient stops behind that surface.
	let mut brightest = pal.chat.to_opaque();
	if let Some([top, bottom]) = pal.backdrop {
		for candidate in [top.to_opaque(), bottom.to_opaque()] {
			if luminance(candidate) > luminance(brightest) {
				brightest = candidate;
			}
		}
	}
	brightest
}
fn stage_fill_for(chat: Color32, backdrop: Color32) -> Color32 {
	let mut tone = chat;
	for _ in 0..64 {
		let composite = backdrop.blend(with_stage_alpha(tone));
		if contrast(STAGE_TEXT, composite) >= 4.5 && contrast(STAGE_MUTED, composite) >= 4.5 {
			break;
		}
		let darker = tone.lerp_to_gamma(Color32::BLACK, 0.18);
		if darker == tone {
			break;
		}
		tone = darker;
	}
	with_stage_alpha(tone)
}
fn with_stage_alpha(color: Color32) -> Color32 {
	let [r, g, b, a] = color.to_srgba_unmultiplied();
	Color32::from_rgba_unmultiplied(r, g, b, (u16::from(a) * 75 / 100) as u8)
}
fn glass_tones(dark: bool, variant: Variant) -> [Color32;2] {
	let [a,b] = match variant {
		Variant::Standard => [0x514295,0x111535],
		Variant::Eclipse => [0x48475f,0x090916],
		Variant::Slate => [0x52667f,0x162235],
		_ => return builtin_colors(true,variant).backdrop.unwrap_or([rgb(0x514295),rgb(0x111535)]),
	};
	if dark { [rgb(a),rgb(b)] } else { [mix(rgb(a),rgb(0xdce5fe),0.52),mix(rgb(b),rgb(0xa6c8f6),0.76)] }
}
pub(crate) fn control_colors(dark: bool, variant: Variant) -> Palette {
	let mut p = opaque_surfaces(resolved_colors(dark, variant));
	if matte() && variant==Variant::Standard {
        let tone=|d,l|rgb(if dark {d}else{l});
        p.base=tone(0x10121b,0xeff1f8);
        p.canvas=p.base;
        p.sidebar=tone(0x191c29,0xffffff);
        p.chat=tone(0x131621,0xf6f7fc);
        p.surface=tone(0x1e2131,0xffffff);
        p.raised=tone(0x252939,0xe8ecf5);
        p.hover=tone(0x30364c,0xe0e5f5);
        p.selected=mix(p.raised,p.accent,if dark {0.32}else{0.16});
        p.border=tone(0x363b50,0xd4d8e6);
        p.text=tone(0xe4e6f4,0x23283b);
        p.text_strong=tone(0xfcfcff,0x12162a);
        p.muted=tone(0xadb4cc,0x505973);
        p.backdrop=None;
        crate::workspace::tune(&mut p,dark);
    } else if built_in_glass() && !dark {
		let tint = glass_tones(false,variant)[0];
		p.base = mix(rgb(0xb9c7e4),tint,0.12);
		p.sidebar = mix(rgb(0xd0dbef),tint,0.10);
		p.chat = mix(rgb(0xe0e7f6),tint,0.08);
		p.raised = rgb(0xd2ddf3);
		p.surface = rgb(0xe0e8fa);
		p.hover = rgb(0xc0cfeb);
		p.selected = rgb(0xb6c4ee);
		p.border = rgb(0x8999bd);
		p.text = rgb(0x192644);
		p.text_strong = rgb(0x101a36);
		p.muted = rgb(0x354464);
	} else if built_in_glass() && variant == Variant::Standard {
		p.base = rgb(0x15162f);
		p.sidebar = rgb(0x20203f);
		p.chat = rgb(0x191b36);
		p.surface = rgb(0x252747);
		p.raised = mix(rgb(0x212644), p.accent, 0.095);
		p.hover = rgb(0x41446a);
		p.selected = mix(rgb(0x282e50), p.accent, 0.26);
		p.border = rgb(0x63668a);
		p.text = rgb(0xedeeff);
		p.text_strong = Color32::WHITE;
		p.muted = rgb(0xd0d4ed);
	}
	p
}
pub fn window_palette(ui: &egui::Ui) -> Palette {
	colors(ui.visuals().dark_mode, variant())
}
fn opaque_surfaces(mut palette: Palette) -> Palette {
	let backdrop = palette
		.backdrop
		.map_or(palette.chat.to_opaque(), |[top, bottom]| {
			mix(top, bottom, 0.5).to_opaque()
		});
	for surface in [
		&mut palette.base,
		&mut palette.sidebar,
		&mut palette.chat,
		&mut palette.raised,
		&mut palette.canvas,
		&mut palette.surface,
	] {
		*surface = backdrop.blend(*surface);
	}
	palette
}
// Rim, corners, haze, shine, direction, dispersion, shadow, bend, HSV, pack, weight, button shape.
pub const OPTICS: [u8;14] = [100,150,46,148,64,50,80,110,181,160,215,2,112,145];
thread_local! {
	static OPTICAL_STYLE: std::cell::Cell<[u8;14]> = const { std::cell::Cell::new(OPTICS) };
}
pub fn set_optics(value: Option<[u8;14]>) { OPTICAL_STYLE.set(value.unwrap_or(OPTICS)); }
pub(crate) fn optics() -> [u8;14] { OPTICAL_STYLE.get() }
pub(crate) fn glass_density() -> u8 { STYLE_GLASS.get().unwrap_or(GLASS_DEFAULT)[10].min(160) }
pub(crate) fn glass_outline() -> u8 { STYLE_GLASS.get().unwrap_or(GLASS_DEFAULT)[9] }
pub(crate) fn button_radius(rect: egui::Rect) -> f32 {
	(4.0 + f32::from(optics()[13])/255.0 * (rect.height()*0.5 - 4.0)).max(0.0)
}

pub const GLASS_DEFAULT: [u8; 11] = [0, 181, 155, 255, 166, 160, 68, 172, 0, 145, 130];
thread_local! {
	static STYLE_GLASS: std::cell::Cell<Option<[u8;11]>> = const { std::cell::Cell::new(None) };
}
pub fn set_glass_style(style: Option<[u8;11]>) { STYLE_GLASS.set(style); }
pub fn glass_hsv(values: &[u8]) -> Color32 {
	let h = f32::from(values[0]) / 255.0;
	let s = f32::from(values[1]) / 255.0;
	let v = f32::from(values[2]) / 255.0;
	let channel = |n: f32| {
		let k = (n + h * 6.0) % 6.0;
		(255.0 * v * (1.0 - s * k.min(4.0 - k).clamp(0.0, 1.0))).round() as u8
	};
	Color32::from_rgb(channel(5.0),channel(3.0),channel(1.0))
}
pub const GLASS_ROWS: u8 = 1;
pub const GLASS_ICONS: u8 = 2;
pub const GLASS_NAMES: u8 = 4;
pub const GLASS_PROFILE: u8 = 8;
thread_local! {
	static GLASS_DISABLED: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}
pub fn set_glass_disabled(bits: u8) { GLASS_DISABLED.set(bits); }
pub(crate) fn glass_on(bit: u8) -> bool {
	GLASS_DISABLED.get() & bit == 0 && (bit == GLASS_PROFILE ||
		built_in_glass())
}

pub(crate) fn glass_card(ui: &egui::Ui, rect: egui::Rect, hot: bool, selected: bool, stage: bool) {
	if !rect.is_positive() || !ui.is_rect_visible(rect) { return; }
	if matte() {
        let p=palette(ui);
        let fill=if stage {rgb(0x202236)} else if selected {p.selected} else if hot {p.hover} else {p.sidebar};
        let radius=crate::workspace::style()[2];
        ui.painter().rect_filled(rect,radius,fill);
        if selected || stage {ui.painter().rect_stroke(rect,radius,(1.,if selected {mix(p.border,p.accent,0.55)}else{p.border}),egui::StrokeKind::Inside);}
        return;
    }
    let accent = palette(ui).accent;
    let dark = ui.visuals().dark_mode || stage;
	let base = if dark { rgb(0x10142c) } else { rgb(0xf5f8ff) };
	let tint = if selected { 0.53 } else if hot { 0.28 } else { 0.08 };
	let opacity = if selected { 0.78 } else if stage && !ui.visuals().dark_mode { 0.63 } else { 0.42 };
	let painter = ui.painter();
	let o = optics();
	let unit = |i: usize| f32::from(o[i])/255.0;
	let radius = 4.0 + unit(1) * if stage { 34.0 } else { 26.0 };
	let density = f32::from(STYLE_GLASS.get().unwrap_or(GLASS_DEFAULT)[10])/130.0;
	let dye = glass_hsv(&o[8..11]);
	let body = mix(mix(base, accent, tint), dye, 0.21);
	let alpha = (opacity*density).min(0.95);
	let alpha = alpha + (1.0-alpha)*unit(2)*0.72;
	for d in [1.0,2.0,3.0] {
		painter.rect_stroke(rect.translate(egui::vec2(0.0,d)),radius,Stroke::new(d,Color32::from_black_alpha((unit(6)*52.0) as u8)),egui::StrokeKind::Inside);
	}
	painter.rect_filled(rect, radius, mix(body,if dark {rgb(0x697093)} else {Color32::WHITE},unit(2)*0.38).gamma_multiply(alpha));
	let rim = if dark { Color32::WHITE } else { accent };
	let strength = f32::from(STYLE_GLASS.get().unwrap_or(GLASS_DEFAULT)[9]) / 160.0;
	// Broad reflections fade before the rounded corners and leave the centre readable.
	let mut mesh = egui::Mesh::default();
	let sheen = mix(dye, Color32::WHITE, if dark { 0.38 } else { 0.12 });
	let light = unit(3)*1.7;
	let angle = unit(4)*std::f32::consts::TAU;
	let gain = if stage { 0.37 } else if hot { 0.48 } else { 0.27 };
	for j in 0..=8 {
		let y = j as f32 / 8.0;
		for i in 0..=24 {
			let x = i as f32 / 24.0;
			let d = x + 0.28 * y * angle.sin() + angle.cos()*0.17 + unit(7)*0.19*(2.0*y-1.0).powi(2);
			let band = |centre: f32| (1.0 - (d - centre).abs() * 5.0).max(0.0).powi(2);
			let fade = (x.min(1.0-x) * 9.0).min(1.0) * (4.0*y*(1.0-y));
			let alpha = gain * light * fade * (band(0.30) + band(1.02));
			mesh.colored_vertex(rect.min + rect.size() * egui::vec2(x,y), sheen.gamma_multiply(alpha));
			if i > 0 && j > 0 {
				let k = j * 25 + i;
				mesh.add_triangle(k-26, k-25, k);
				mesh.add_triangle(k-26, k, k-1);
			}
		}
	}
	painter.add(mesh);
	if selected && !stage {
		let marker = egui::Rect::from_center_size(rect.left_center()+egui::vec2(2.5,0.0),egui::vec2(3.0,rect.height()*0.43));
		painter.rect_filled(marker,2,if dark { Color32::WHITE } else { palette(ui).text_strong });
	}
	let edge = if selected { 0.7 } else if hot { 0.52 } else { 0.24 };
	let width = unit(0)*(rect.height()*0.32).min(18.0);
	for (w, a) in [(width, 0.035*light), (width*0.45, 0.05*light), (1.0, edge*strength)] {
		if w < 0.5 { continue; }
		painter.rect_stroke(rect, radius, Stroke::new(w, rim.gamma_multiply(a)), egui::StrokeKind::Inside);
	}
	if o[5] > 0 {
		for i in 0..12 {
			let t = i as f32 / 12.0;
			let hue = o[8].wrapping_add(42).wrapping_sub(i*7);
			let clip = rect.with_min_x(rect.left()+rect.width()*t)
				.with_max_x(rect.left()+rect.width()*(t+1.0/12.0));
			painter.with_clip_rect(clip).rect_stroke(rect,radius,Stroke::new(1.5,glass_hsv(&[hue,180,255]).gamma_multiply(unit(5)*0.55)),egui::StrokeKind::Inside);
		}
	}
	for (depth, alpha) in [(18.0, 0.035), (9.0, 0.05), (4.0, 0.075), (1.5, 0.31)] {
		let clip = if angle.sin() >= 0.0 { rect.with_max_y(rect.top()+depth) } else { rect.with_min_y(rect.bottom()-depth) };
		painter.with_clip_rect(clip)
			.rect_stroke(rect, radius, Stroke::new(depth, Color32::WHITE.gamma_multiply(alpha * light)), egui::StrokeKind::Inside);
	}
	if hot && let Some(pos) = ui.ctx().pointer_hover_pos() {
		let x = pos.x.clamp(rect.left()+radius.min(rect.width()/2.0), rect.right()-radius.min(rect.width()/2.0));
		for i in 1..=12 {
			let w = (i as f32 * 6.0).min((x-rect.left()).min(rect.right()-x));
			painter.hline(x-w..=x+w, rect.top()+1.0, Stroke::new(1.5, Color32::from_white_alpha(22)));
		}
	}
}

pub(crate) fn lens(ui: &egui::Ui, rect: egui::Rect, hot: bool, selected: bool, round: bool) {
	if !ui.is_rect_visible(rect) || !rect.is_positive() { return; }
	let p = palette(ui);
	let dark = ui.visuals().dark_mode;
	let shine = if dark { Color32::WHITE } else { p.accent };
	let radius = if round { button_radius(rect) } else { 13.0 };
	let fill = if dark && !round {
		if selected { mix(rgb(0x252948), p.accent, 0.34).gamma_multiply(0.91) }
		else { rgb(0x10152e).gamma_multiply(if hot { 0.36 } else { 0.56 }) }
	} else if selected { mix(p.accent, shine, 0.32).gamma_multiply(0.45) }
		else { shine.gamma_multiply(if hot { 0.14 } else { 0.045 }) };
	let style = STYLE_GLASS.get().unwrap_or(GLASS_DEFAULT);
	let fill = if round && !selected {
		mix(shine,p.accent,0.65).gamma_multiply(if hot { 0.32 } else { 0.16 })
	} else { fill };
	let fill = fill.gamma_multiply((f32::from(style[10])/130.0).min(1.5));
	let edge = shine.gamma_multiply((if selected { 0.64 } else if hot { 0.46 } else { 0.15 }) * f32::from(style[9]) / 160.0);
	ui.painter().rect(rect, radius, fill, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
	let inner = rect.shrink(1.5);
	if inner.is_positive() {
		let glint = ((if selected || hot { 76.0 } else { 28.0 }) * f32::from(optics()[3])/148.0) as u8;
		for (depth, alpha) in [(1.0, glint), (3.0, glint / 3), (6.0, glint / 7)] {
			ui.painter().with_clip_rect(inner.with_max_y(inner.top() + depth))
				.rect_filled(inner, radius, Color32::from_white_alpha(alpha));
		}
	}
	if selected && !round {
		ui.painter().rect_filled(egui::Rect::from_center_size(rect.left_center()+egui::vec2(2.0,0.0),egui::vec2(3.0,rect.height()*0.48)), 2, shine);
	}
}

pub(crate) fn rail_rim(ui: &egui::Ui, face: egui::Rect, radius: u8, lit: f32) {
	let p = ui.painter();
	let rim = face.expand(0.85);
	let r = radius + 1;
	p.rect_stroke(rim.expand(0.8), r+1, Stroke::new(1.0, Color32::from_black_alpha(96)), egui::StrokeKind::Outside);
	p.rect_stroke(rim, r, Stroke::new(1.15, Color32::from_white_alpha((128.0 + 92.0 * lit) as u8)), egui::StrokeKind::Inside);
	p.with_clip_rect(rim.with_max_y(rim.top()+rim.height()*0.32))
		.rect_stroke(rim, r, Stroke::new(1.3, Color32::from_white_alpha(180)), egui::StrokeKind::Inside);
}

pub fn paint_backdrop(ctx: &egui::Context) {
	let dark = ctx.theme() == egui::Theme::Dark;
	let palette = colors(dark, variant());
	let has_image = BACKGROUND_IMAGE.with(|image| image.borrow().is_some());
	if palette.backdrop.is_none() && !has_image {
		return;
	}
	let [top, bottom] = palette.backdrop.unwrap_or_else(|| {
		let (enabled, transparency, _) = window_effects();
		let mut base = resolved_colors(dark, variant()).base.to_opaque();
		if enabled {
			base = base.gamma_multiply(f32::from(100 - transparency) / 100.0);
		}
		[base; 2]
	});
	let rect = ctx.content_rect();
	let mut mesh = egui::Mesh::default();
	let mid = Color32::from_rgba_premultiplied(
		((top.r() as u16 + bottom.r() as u16) / 2) as u8,
		((top.g() as u16 + bottom.g() as u16) / 2) as u8,
		((top.b() as u16 + bottom.b() as u16) / 2) as u8,
		((top.a() as u16 + bottom.a() as u16) / 2) as u8,
	);
	mesh.colored_vertex(rect.left_top(), top);
	mesh.colored_vertex(rect.right_top(), mid);
	mesh.colored_vertex(rect.right_bottom(), bottom);
	mesh.colored_vertex(rect.left_bottom(), mid);
	mesh.add_triangle(0, 1, 2);
	mesh.add_triangle(0, 2, 3);
	ctx.layer_painter(egui::LayerId::background())
		.add(egui::Shape::mesh(mesh));
	if built_in_glass() && !has_image {
		paint_xcord_glass(
			&ctx.layer_painter(egui::LayerId::background()),
			rect,
			top,
			bottom,
			dark,
		);
	}
	BACKGROUND_IMAGE.with(|image| {
		if let Some((_, texture)) = image.borrow().as_ref() {
			let background = EXTENSION_THEME
				.get()
				.and_then(|palettes| palettes[usize::from(dark)].background)
				.unwrap_or_default();
			if background.target != extensions::BackgroundTarget::Window {
				return;
			}
			paint_background_image(
				&ctx.layer_painter(egui::LayerId::background()),
				rect,
				texture,
				translucent_background(background),
			);
		}
	});
}

pub(crate) fn paint_xcord_glass(
	painter: &egui::Painter,
	rect: egui::Rect,
	top: Color32,
	bottom: Color32,
	dark: bool,
) {
	if !rect.is_positive() || !painter.clip_rect().intersects(rect) { return; }
	let custom = STYLE_GLASS.get().filter(|v| v[1..7] != GLASS_DEFAULT[1..7]);
	let options = STYLE_GLASS.get().unwrap_or(GLASS_DEFAULT);
	let preset = variant() != Variant::Standard && custom.is_none();
	let tones = glass_tones(true,variant());
	let tint = if preset { mix(tones[0],Color32::WHITE,0.18) } else { glass_hsv(&options[1..4]) };
	let foundation = if preset { tones[1] } else { glass_hsv(&options[4..7]) };
	let base_tone = if dark { mix(rgb(0x08091a), foundation, 0.62) } else { mix(rgb(0xdde8fd), foundation, 0.25) };
	// Flat and linear backgrounds need neither a texture nor a repaint clock.
	let opacity = f32::from(top.a())/255.0;
	if options[0] == 1 {
		painter.rect_filled(rect,0,base_tone.gamma_multiply(opacity));
		return;
	}
	if options[0] == 2 {
		let mut mesh = egui::Mesh::default();
		for (p,t) in [(rect.left_top(),0.0),(rect.right_top(),0.5),(rect.left_bottom(),0.5),(rect.right_bottom(),1.0)] {
			mesh.colored_vertex(p,mix(base_tone,tint,t*if dark {0.58} else {0.24}).gamma_multiply(opacity));
		}
		mesh.add_triangle(0,1,2);
		mesh.add_triangle(2,1,3);
		painter.add(mesh);
		return;
	}
	let ctx = painter.ctx();
	let (active,time,pointer,dragging) = ctx.input(|i| (
		i.focused && i.viewport().minimized != Some(true) && i.viewport().occluded != Some(true),
		i.time,i.pointer.hover_pos(),i.pointer.primary_down(),
	));
	let phase = time * f64::from(options[8]) * 0.004;
	let motion = if options[8] != 0 {
		if active { ctx.request_repaint(); }
		phase.sin() as f32 * 0.10
	} else { 0.0 };

	// A bounded pair of textures per context. Motion and pointer movement change
	// only the sampling coordinates. Never hold the context lock during upload.
	let slot = egui::Id::unique(("xcord-silk",rect == ctx.content_rect(),rect.height()<=110.0));
	let key = egui::Id::unique((top.to_opaque(),bottom.to_opaque(),dark,tint,foundation,custom.is_some(),preset,options[7]));
	type Cache = (egui::Id, bool, egui::TextureHandle);
	let stored = ctx.data(|d| d.get_temp::<Cache>(slot));
	let texture = if let Some((_,_,handle)) = stored.filter(|(k,small,_)| *k==key && (!*small || dragging)) {
		handle
	} else {
		// During palette scrubbing use a cheaper draft, refreshed on release.
		let (width,height) = if dragging {(160,96)} else {(640,360)};
		let mut pixels = Vec::with_capacity(width*height);
		let strength = f32::from(options[7])/172.0;
		let highlight = if dark {rgb(0xe4eaff)} else {rgb(0xf6faff)};
		for j in 0..height {
			let v = j as f32 / (height-1) as f32;
			for i in 0..width {
				let u = i as f32 / (width-1) as f32 * 1.24 - 0.12;
				let arc = v - 0.64 - 0.26 * (u * 5.3 + 0.45).sin();
				let band = (-arc * arc * 24.0).exp();
				let fold = u + v*0.49 + 0.075 * (v*6.0+u*3.0).sin();
				let ridge = |d:f32,w:f32| (-(d/w).powi(2)).exp();
				let reflection = ridge(fold-0.42,0.071) + ridge(fold-1.14,0.105);
				let silk = ridge(fold-0.36,0.017) + ridge(fold-1.04,0.021);
				let rim = ridge(arc,0.019);
				let shade = if dark {
					let base = if custom.is_some() { mix(base_tone,tint,(1.0-u).max(0.0)*0.22) }
						else { mix(top.to_opaque(),bottom.to_opaque(),((u+v)*0.5).clamp(0.0,1.0)) };
					let hue = if custom.is_some() || preset {tint} else {mix(tint,rgb(0x48cbff),(u*7.0).sin().abs())};
					let wash = mix(base,hue,band*0.82);
					let shade = mix(wash,rgb(0x070b22),0.48+0.24*(fold*19.0).cos());
					let edge = if custom.is_some() || preset {foundation} else {rgb(0x92e4ff)};
					mix(shade,mix(tint,edge,v),reflection*0.87)
				} else {
					mix(mix(base_tone,tint,0.12+0.18*band),rgb(0x98cce9),0.38*reflection)
				};
				let glint = (silk*0.58+rim*0.35)*strength;
				pixels.push(mix(base_tone,mix(shade,highlight,glint.min(1.0)),strength.min(1.0)));
			}
		}
		let handle = ctx.load_texture("X-Cord silk",egui::ColorImage::new([width,height],pixels),egui::TextureOptions::LINEAR);
		ctx.data_mut(|d| d.insert_temp(slot,(key,dragging,handle.clone())));
		handle
	};
	let lens = pointer.map_or(egui::vec2(0.18,0.10),|p| (p-rect.min)/rect.size());
	let (cols,rows) = (40u32,24u32);
	let mut mesh = egui::Mesh::with_texture(texture.id());
	mesh.vertices.reserve(((cols+1)*(rows+1)) as usize);
	mesh.indices.reserve((cols*rows*6) as usize);
	for j in 0..=rows {
		for i in 0..=cols {
			let uv = egui::vec2(i as f32 / cols as f32,j as f32 / rows as f32);
			let delta = uv-lens;
			let influence = (1.0-delta.length_sq()*3.2).max(0.0);
			let sample = uv-delta*(0.095*influence*influence);
			let color = Color32::from_white_alpha(top.a());
			mesh.vertices.push(egui::epaint::Vertex {
				pos: rect.min+uv*rect.size(),
				uv: egui::pos2((sample.x+motion+0.12)/1.24,sample.y),
				color,
			});
			if i>0 && j>0 {
				let d=j*(cols+1)+i;
				mesh.add_triangle(d-cols-2,d-cols-1,d);
				mesh.add_triangle(d-cols-2,d,d-1);
			}
		}
	}
	painter.add(mesh);
}

pub const SEMIBOLD: &str = "semibold";
pub const MEDIUM: &str = "medium";
pub const ON_ACCENT: [&str; 3] = ["on accent", "on accent medium", "on accent semibold"];
const WEIGHTS_KEY: &str = "serein-font-weights";
// Called by `fonts::install` for one context; until then the weight families resolve to
// the default face so headless contexts (tests) never reference an unknown family.
thread_local! {
	// One context per UI thread, compared by egui's Arc identity; headless contexts stay isolated.
	static WEIGHT_CONTEXT: std::cell::RefCell<Option<(egui::Context, bool)>> = const { std::cell::RefCell::new(None) };
}
pub fn weights_installed(ctx: &egui::Context) {
	ctx.data_mut(|d| d.insert_temp(egui::Id::unique(WEIGHTS_KEY), true));
	WEIGHT_CONTEXT.with(|cache| *cache.borrow_mut() = Some((ctx.clone(), true)));
}
fn weight(ctx: &egui::Context, name: &str) -> FontFamily {
	let installed = WEIGHT_CONTEXT.with(|cache| {
		let mut cache = cache.borrow_mut();
		if let Some((cached, installed)) = &*cache
			&& cached == ctx
		{
			return *installed;
		}
		let installed =
			ctx.data(|d| d.get_temp::<bool>(egui::Id::unique(WEIGHTS_KEY))) == Some(true);
		*cache = Some((ctx.clone(), installed));
		installed
	});
	if installed {
		{
			static MEDIUM_NAME: std::sync::OnceLock<std::sync::Arc<str>> =
				std::sync::OnceLock::new();
			static SEMIBOLD_NAME: std::sync::OnceLock<std::sync::Arc<str>> =
				std::sync::OnceLock::new();
			let cached = if name == MEDIUM {
				&MEDIUM_NAME
			} else {
				&SEMIBOLD_NAME
			};
			FontFamily::Name(cached.get_or_init(|| name.into()).clone())
		}
	} else {
		FontFamily::Proportional
	}
}
pub fn semibold_family(ctx: &egui::Context) -> FontFamily {
	weight(ctx, SEMIBOLD)
}
pub fn medium_family(ctx: &egui::Context) -> FontFamily {
	weight(ctx, MEDIUM)
}
pub fn semibold(ui: &egui::Ui, text: impl Into<String>, size: f32) -> RichText {
	RichText::new(text).font(FontId::new(size, semibold_family(ui.ctx())))
}
pub fn medium(ui: &egui::Ui, text: impl Into<String>, size: f32) -> RichText {
	RichText::new(text).font(FontId::new(size, medium_family(ui.ctx())))
}

pub fn regular(_ui: &egui::Ui, text: impl Into<String>, size: f32) -> RichText {
	RichText::new(text).font(FontId::new(size, FontFamily::Proportional))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
	Regular,
	Medium,
	Semibold,
}

pub fn family(ctx: &egui::Context, weight: Weight) -> FontFamily {
	match weight {
		Weight::Regular => FontFamily::Proportional,
		Weight::Medium => medium_family(ctx),
		Weight::Semibold => semibold_family(ctx),
	}
}

pub fn ink_family(ui: &egui::Ui, weight: Weight, text: Color32, surface: Color32) -> FontFamily {
	if surface.a() > 0 && ui.visuals().dark_mode == (luminance(text) < luminance(surface)) {
		static NAMES: [std::sync::LazyLock<std::sync::Arc<str>>; 3] = [
			std::sync::LazyLock::new(|| ON_ACCENT[0].into()),
			std::sync::LazyLock::new(|| ON_ACCENT[1].into()),
			std::sync::LazyLock::new(|| ON_ACCENT[2].into()),
		];
		let index = match weight {
			Weight::Regular => 0,
			Weight::Medium => 1,
			Weight::Semibold => 2,
		};
		let family = FontFamily::Name(NAMES[index].clone());
		// Only a palette whose accent text runs against the appearance publishes the twins;
		// every other context keeps the ordinary face.
		if ui.fonts(|fonts| fonts.definitions().families.contains_key(&family)) {
			return family;
		}
	}
	family(ui.ctx(), weight)
}

const DARK_RAMP: FontColorTransferFunction = FontColorTransferFunction::Gamma(0.5);
const THIN_DARK_RAMP: FontColorTransferFunction = FontColorTransferFunction::Gamma(1.0);

fn thin_dark_text(ctx: &egui::Context) -> bool {
	crate::interface_tweaks::on(ctx, extensions::InterfaceTweak::ThinDarkText)
}

pub(crate) fn sync_thin_dark_text(ctx: &egui::Context) {
	let style = ctx.style_of(egui::Theme::Dark);
	let thin = style.visuals.text_options.color_transfer_function == THIN_DARK_RAMP;
	if thin != thin_dark_text(ctx) {
		apply(ctx);
		// This pass already started with the old ramp.
		ctx.request_repaint();
	}
}

pub(crate) fn sync_on_accent(ctx: &egui::Context) {
	let dark = ctx.theme() == egui::Theme::Dark;
	let p = palette_for(ctx);
	let ramp = (dark == (luminance(p.accent_text) < luminance(p.accent))).then_some(if dark {
		FontColorTransferFunction::Off
	} else {
		DARK_RAMP
	});
	crate::fonts::set_on_accent(ctx, ramp);
}
pub(crate) fn jumbo_emoji(ui: &mut egui::Ui) {
	if let Some(font) = ui.style_mut().text_styles.get_mut(&egui::TextStyle::Body) {
		font.size *= 1.875;
	}
}
pub fn eyebrow(ui: &egui::Ui, text: impl Into<String>, color: Color32) -> RichText {
	let text = text.into();
	semibold(
		ui,
		crate::i18n::translate_if_key(&text).to_uppercase(),
		12.0,
	)
	.color(color)
}

fn is_activate_target(sense: egui::Sense) -> bool {
	sense.senses_click() && (!sense.senses_drag() || sense.is_focusable())
}

pub(crate) fn menu_anchor_sense() -> egui::Sense {
	egui::Sense::focusable_noninteractive()
}

// Registered once per context, including when appearance settings reapply the theme.
struct ClickableCursor;
impl egui::Plugin for ClickableCursor {
	fn debug_name(&self) -> &'static str {
		"Clickable cursor"
	}
	fn on_end_pass(&mut self, ui: &mut egui::Ui) {
		let ctx = ui.ctx();
		if ctx.output(|output| output.cursor_icon) != egui::CursorIcon::Default {
			return;
		}
		let hovered = ctx.interaction_snapshot(|snapshot| snapshot.hovered.clone());
		if hovered.into_iter().any(|id| {
			ctx.read_response(id).is_some_and(|response| {
				response.enabled() && response.hovered() && is_activate_target(response.sense)
			})
		}) {
			ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
		}
	}
}

pub fn set_reduced_motion(ctx: &egui::Context, reduced: bool) {
	crate::motion::set_reduced(ctx, reduced);
}

pub fn apply(ctx: &egui::Context) {
	ctx.options_mut(|options| {
		let settle = std::num::NonZeroUsize::new(3).unwrap();
		if options.max_passes < settle {
			options.max_passes = settle;
		}
	});
	ctx.add_plugin(ClickableCursor);
	// Tests read what a pass painted; a closing menu's fading copy is not part of the page.
	#[cfg(not(test))]
	crate::motion::install(ctx);
	crate::select::install(ctx);
	let variant = variant();
	let metrics = EXTENSION_STYLE.get();
	let item_spacing = metrics.item_spacing.unwrap_or([8, 8]);
	let button_padding = metrics.button_padding.unwrap_or([12, 6]);
	for theme in [egui::Theme::Dark, egui::Theme::Light] {
		let p = control_colors(theme == egui::Theme::Dark, variant);
		let mut style = (*ctx.style_of(theme)).clone();
		style.text_styles.insert(
			egui::TextStyle::Heading,
			FontId::new(
				f32::from(metrics.heading_size.unwrap_or(20)),
				semibold_family(ctx),
			),
		);
		style.text_styles.insert(
			egui::TextStyle::Body,
			FontId::proportional(f32::from(metrics.body_size.unwrap_or(15))),
		);
		style.text_styles.insert(
			egui::TextStyle::Button,
			FontId::new(
				f32::from(metrics.button_size.unwrap_or(14)),
				medium_family(ctx),
			),
		);
		style.text_styles.insert(
			egui::TextStyle::Small,
			FontId::proportional(f32::from(metrics.small_size.unwrap_or(12))),
		);
		style.text_styles.insert(
			egui::TextStyle::Monospace,
			FontId::monospace(f32::from(metrics.monospace_size.unwrap_or(14))),
		);
		style.spacing.item_spacing =
			egui::vec2(f32::from(item_spacing[0]), f32::from(item_spacing[1]));
		style.spacing.button_padding =
			egui::vec2(f32::from(button_padding[0]), f32::from(button_padding[1]));
		style.spacing.interact_size.y = f32::from(metrics.control_height.unwrap_or(32));
		style.spacing.menu_margin = egui::Margin::same(8);
		style.visuals.panel_fill = p.chat;
		style.visuals.text_options.font_hinting = false;
		style.visuals.text_options.subpixel_binning = true;
		style.visuals.text_options.color_transfer_function = if theme == egui::Theme::Dark {
			if thin_dark_text(ctx) {
				THIN_DARK_RAMP
			} else {
				DARK_RAMP
			}
		} else {
			FontColorTransferFunction::Off
		};
		style.visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
		style.visuals.window_fill = p.raised.to_opaque();
		style.visuals.window_corner_radius = metrics.window_radius.unwrap_or(12).into();
		style.visuals.menu_corner_radius = metrics.menu_radius.unwrap_or(12).into();
		style.visuals.window_stroke = Stroke::new(1.0, p.border);
		style.visuals.window_shadow = egui::epaint::Shadow {
			offset: [0, 8],
			blur: 24,
			spread: 0,
			color: Color32::from_black_alpha(if theme == egui::Theme::Dark { 120 } else { 40 }),
		};
		style.visuals.popup_shadow = style.visuals.window_shadow;
		style.visuals.override_text_color = Some(p.text);
		style.visuals.weak_text_color = Some(p.muted);
		style.visuals.hyperlink_color = p.link;
		style.visuals.extreme_bg_color = p.raised;
		style.visuals.text_edit_bg_color = Some(p.raised);
		style.visuals.code.bg_color = p.raised;
		style.visuals.faint_bg_color = p.hover;
		style.visuals.selection.bg_fill = p.accent.gamma_multiply(0.35);
		style.visuals.selection.stroke = Stroke::new(1.0, p.accent);
		style.visuals.text_cursor.stroke = Stroke::new(2.0, p.text);
		for widget in [
			&mut style.visuals.widgets.noninteractive,
			&mut style.visuals.widgets.inactive,
			&mut style.visuals.widgets.hovered,
			&mut style.visuals.widgets.active,
			&mut style.visuals.widgets.open,
		] {
			widget.corner_radius = metrics.widget_radius.unwrap_or(8).into();
			widget.fg_stroke = Stroke::new(1.0, p.text);
			widget.bg_stroke = Stroke::NONE;
			widget.expansion = 0.0;
		}
		style.visuals.widgets.noninteractive.bg_fill = p.sidebar;
		style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
		style.visuals.widgets.inactive.bg_fill = p.raised;
		style.visuals.widgets.inactive.weak_bg_fill = p.raised;
		style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
		style.visuals.widgets.hovered.bg_fill = p.selected;
		style.visuals.widgets.hovered.weak_bg_fill = p.hover;
		style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text_strong);
		style.visuals.widgets.active.bg_fill = p.selected;
		style.visuals.widgets.active.weak_bg_fill = p.selected;
		style.visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text_strong);
		style.visuals.widgets.open.bg_fill = p.selected;
		style.visuals.widgets.open.weak_bg_fill = p.selected;
		style.visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.text_strong);
		ctx.set_style_of(theme, style);
	}
	ctx.options_mut(|options| {
		options.input_options.line_scroll_speed = crate::scroll::DISCORD_LINE_SCROLL_SPEED;
		// egui times double clicks release to release with 0.3 s, shorter than the 0.5 s
		// macOS and Windows default, so ordinary double clicks fell back to caret placement
		// instead of selecting a word.
		options.input_options.max_double_click_delay = 0.5;
	});
	sync_on_accent(ctx);
}
pub const TITLE_BAR_HEIGHT: f32 = 36.0;
pub const TRAFFIC_LIGHT_INSET: f32 = if cfg!(target_os = "macos") { 72.0 } else { 0.0 };

pub const WINDOW_CONTROLS_WIDTH: f32 = if cfg!(target_os = "windows") {
	3.0 * 46.0
} else {
	0.0
};

pub const WINDOW_CAPTION_HEIGHT: f32 = if cfg!(target_os = "windows") {
	56.0
} else {
	TITLE_BAR_HEIGHT
};

pub fn window_drag(ui: &mut egui::Ui, rect: egui::Rect) {
	// The OS owns dragging. Sensing only clicks lets child caption buttons win hit testing.
	let response = ui.interact(
		rect,
		ui.scope_id().with("window-drag"),
		egui::Sense::click(),
	);
	// StartDrag must reach the window backend on the press, before egui's drag threshold.
	if !response.is_pointer_button_down_on()
		|| !ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary))
	{
		return;
	}
	// The OS drag loop swallows the release on macOS and Linux, so egui never reports a
	// double click there; pair consecutive presses instead.
	let press_id = response.id.with("last-press");
	let (time, pos, maximized) = ui.input(|i| {
		(
			i.time,
			i.pointer.interact_pos(),
			i.viewport().maximized.unwrap_or(false),
		)
	});
	let (delay, distance) = ui.ctx().options(|options| {
		(
			options.input_options.max_double_click_delay,
			options.input_options.max_click_dist,
		)
	});
	let last = ui.data_mut(|data| data.remove_temp::<(f64, egui::Pos2)>(press_id));
	let double = last.zip(pos).is_some_and(|((last_time, last_pos), pos)| {
		time - last_time < delay && last_pos.distance(pos) <= distance
	});
	if double {
		ui.ctx()
			.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
		return;
	}
	if let Some(pos) = pos {
		ui.data_mut(|data| data.insert_temp(press_id, (time, pos)));
	}
	ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
}

pub(crate) fn resize_handles(
	rect: egui::Rect,
) -> [(egui::Rect, egui::ResizeDirection, egui::CursorIcon); 8] {
	use egui::{CursorIcon as C, ResizeDirection as D};
	let (l, r, t, b) = (rect.left(), rect.right(), rect.top(), rect.bottom());
	let edge = 5.0;
	let corner = 12.0;
	let (north_end, east_start) = if cfg!(target_os = "windows") {
		(WINDOW_CONTROLS_WIDTH, WINDOW_CAPTION_HEIGHT)
	} else if cfg!(target_os = "linux") {
		// The GTK buttons' trailing 8 pt is the only strip right of Close, so the
		// north handle ends there and the corner cell starts there.
		(8.0, corner)
	} else {
		(corner, corner)
	};
	let rect_at = |min: [f32; 2], max: [f32; 2]| egui::Rect::from_min_max(min.into(), max.into());
	[
		(
			rect_at([l, t], [l + corner, t + corner]),
			D::NorthWest,
			C::ResizeNwSe,
		),
		(
			rect_at([l, b - corner], [l + corner, b]),
			D::SouthWest,
			C::ResizeNeSw,
		),
		(
			rect_at([r - corner, b - corner], [r, b]),
			D::SouthEast,
			C::ResizeNwSe,
		),
		(
			rect_at([l + corner, t], [r - north_end, t + edge]),
			D::North,
			C::ResizeVertical,
		),
		(
			rect_at([l + corner, b - edge], [r - corner, b]),
			D::South,
			C::ResizeVertical,
		),
		(
			rect_at([l, t + corner], [l + edge, b - corner]),
			D::West,
			C::ResizeHorizontal,
		),
		(
			rect_at([r - edge, t + east_start], [r, b - corner]),
			D::East,
			C::ResizeHorizontal,
		),
		(
			if cfg!(target_os = "windows") {
				// Windows caption buttons fill the corner.
				egui::Rect::NOTHING
			} else if cfg!(target_os = "linux") {
				// Only the 8 pt strip right of Close (which ends 8 pt from the right
				// edge), so diagonal resize survives without covering the button.
				rect_at([r - 8.0, t], [r, t + corner])
			} else {
				rect_at([r - corner, t], [r, t + corner])
			},
			D::NorthEast,
			C::ResizeNeSw,
		),
	]
}

pub fn window_resize(ctx: &egui::Context) {
	window_resize_if(ctx, cfg!(target_os = "windows"));
}

pub fn window_resize_if(ctx: &egui::Context, active: bool) {
	if !active
		|| ctx.input(|i| {
			i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)
		}) {
		return;
	}
	let rect = ctx.viewport_rect();
	let handles = resize_handles(rect).into_iter().enumerate();
	for (index, (handle, direction, cursor)) in
		handles.filter(|(_, (handle, ..))| handle.is_positive())
	{
		egui::Area::new(egui::Id::unique(("window-resize", index)))
			.order(egui::Order::Foreground)
			.fixed_pos(handle.min)
			.constrain(false)
			.default_size(handle.size())
			.movable(false)
			.show(ctx, |ui| {
				let (_, response) = ui.allocate_exact_size(handle.size(), egui::Sense::click());
				let response = response.on_hover_cursor(cursor);
				if response.is_pointer_button_down_on()
					&& ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary))
				{
					ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
				}
			});
	}
}

pub fn window_controls(ui: &mut egui::Ui) {
	if cfg!(target_os = "linux") {
		gtk_window_controls(ui);
		return;
	}
	if !cfg!(target_os = "windows") {
		return;
	}
	let p = palette(ui);
	let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
	let height = ui.available_height().max(TITLE_BAR_HEIGHT);
	let saved_spacing = ui.spacing().item_spacing.x;
	ui.spacing_mut().item_spacing.x = 0.0;
	let caption =
		|ui: &mut egui::Ui, label: &str, danger: bool| -> (egui::Response, egui::Rect, Color32) {
			let label = crate::i18n::translate_if_key(label);
			let label = label.as_str();
			let (rect, response) =
				ui.allocate_exact_size(egui::vec2(46.0, height), egui::Sense::click());
			response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
			let hovered = response.hovered() || response.has_focus();
			let active = response.is_pointer_button_down_on();
			if active && danger {
				ui.painter().rect_filled(rect, 0.0, rgb(0x8b0a14));
			} else if hovered && danger {
				ui.painter().rect_filled(rect, 0.0, rgb(0xc42b1c));
			} else if active {
				ui.painter().rect_filled(rect, 0.0, p.selected);
			} else if hovered {
				ui.painter().rect_filled(rect, 0.0, p.hover);
			}
			let color = if (hovered || active) && danger {
				Color32::WHITE
			} else if hovered || active {
				p.text_strong
			} else {
				p.text
			};
			(response, rect, color)
		};

	let (close, rect, color) = caption(ui, "archives-show-close", true);
	let c = rect.center();
	let stroke = Stroke::new(1.0, color);
	ui.painter().line_segment(
		[c + egui::vec2(-5.0, -5.0), c + egui::vec2(5.0, 5.0)],
		stroke,
	);
	ui.painter().line_segment(
		[c + egui::vec2(-5.0, 5.0), c + egui::vec2(5.0, -5.0)],
		stroke,
	);
	if close.clicked() {
		ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
	}

	let (toggle, rect, color) = caption(
		ui,
		if maximized {
			"settings-activity-restore"
		} else {
			"window-maximize"
		},
		false,
	);
	let c = rect.center();
	let stroke = Stroke::new(1.0, color);
	if maximized {
		// Native Windows 11 restore glyph: two overlapping squares with 1px stroke.
		let back_top_left = c + egui::vec2(-2.0, -5.0);
		let back_top_right = c + egui::vec2(5.0, -5.0);
		let back_bottom_right = c + egui::vec2(5.0, 2.0);
		ui.painter()
			.line_segment([back_top_left, back_top_right], stroke);
		ui.painter()
			.line_segment([back_top_right, back_bottom_right], stroke);
		ui.painter()
			.line_segment([c + egui::vec2(3.0, 2.0), back_bottom_right], stroke);
		ui.painter()
			.line_segment([back_top_left, c + egui::vec2(-2.0, -3.0)], stroke);

		let front = egui::Rect::from_min_max(c + egui::vec2(-5.0, -2.0), c + egui::vec2(3.0, 6.0));
		let base_color = window_palette(ui).base;
		ui.painter().rect_filled(front, 0.0, base_color);
		ui.painter()
			.rect_stroke(front, 0.0, stroke, egui::StrokeKind::Middle);
	} else {
		let square = egui::Rect::from_center_size(c, egui::Vec2::splat(10.0));
		ui.painter()
			.rect_stroke(square, 0.0, stroke, egui::StrokeKind::Middle);
	}
	if toggle.clicked() {
		ui.ctx()
			.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
	}

	let (minimize, rect, color) = caption(ui, "app-menu-minimize", false);
	let c = rect.center();
	let stroke = Stroke::new(1.0, color);
	ui.painter().line_segment(
		[c + egui::vec2(-5.0, 0.0), c + egui::vec2(5.0, 0.0)],
		stroke,
	);
	if minimize.clicked() {
		ui.ctx()
			.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
	}
	ui.add_space(12.0);
	ui.spacing_mut().item_spacing.x = saved_spacing;
}

fn gtk_window_controls(ui: &mut egui::Ui) {
	let p = palette(ui);
	let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
	let saved_spacing = ui.spacing().item_spacing.x;
	ui.spacing_mut().item_spacing.x = 6.0;
	ui.add_space(8.0);
	let button = |ui: &mut egui::Ui, label: &str| -> (egui::Response, egui::Rect, Color32) {
		let label = crate::i18n::translate_if_key(label);
		let label = label.as_str();
		let (rect, response) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
		response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
		let active = response.is_pointer_button_down_on();
		let hovered = response.hovered() || response.has_focus();
		let fill = if active {
			p.selected
		} else if hovered {
			p.hover
		} else {
			p.hover.gamma_multiply(0.55)
		};
		ui.painter().circle_filled(rect.center(), 12.0, fill);
		let color = if hovered || active {
			p.text_strong
		} else {
			p.text
		};
		(response, rect, color)
	};
	let (close, rect, color) = button(ui, "archives-show-close");
	let (c, stroke) = (rect.center(), Stroke::new(1.6, color));
	ui.painter().line_segment(
		[c + egui::vec2(-3.5, -3.5), c + egui::vec2(3.5, 3.5)],
		stroke,
	);
	ui.painter().line_segment(
		[c + egui::vec2(-3.5, 3.5), c + egui::vec2(3.5, -3.5)],
		stroke,
	);
	if close.clicked() {
		ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
	}
	let (toggle, rect, color) = button(
		ui,
		if maximized {
			"settings-activity-restore"
		} else {
			"window-maximize"
		},
	);
	let (c, stroke) = (rect.center(), Stroke::new(1.6, color));
	if maximized {
		// The back window shows only where the front one does not cover it; the button fill
		// is translucent, so it cannot mask the overlap.
		let back = [
			(-2.0, -2.0),
			(-2.0, -4.5),
			(4.5, -4.5),
			(4.5, 2.0),
			(2.0, 2.0),
		]
		.map(|(x, y)| c + egui::vec2(x, y));
		ui.painter().add(egui::Shape::line(back.to_vec(), stroke));
		let front = egui::Rect::from_min_max(c + egui::vec2(-4.5, -2.0), c + egui::vec2(2.0, 4.5));
		ui.painter()
			.rect_stroke(front, 1.0, stroke, egui::StrokeKind::Middle);
	} else {
		let square = egui::Rect::from_center_size(c, egui::Vec2::splat(8.0));
		ui.painter()
			.rect_stroke(square, 1.5, stroke, egui::StrokeKind::Middle);
	}
	if toggle.clicked() {
		ui.ctx()
			.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
	}
	if MINIMIZE_AVAILABLE.load(Ordering::Relaxed) {
		let (minimize, rect, color) = button(ui, "app-menu-minimize");
		let c = rect.center();
		ui.painter().line_segment(
			[c + egui::vec2(-4.0, 3.0), c + egui::vec2(4.0, 3.0)],
			Stroke::new(1.6, color),
		);
		if minimize.clicked() {
			ui.ctx()
				.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
		}
	}
	ui.spacing_mut().item_spacing.x = saved_spacing;
}

pub fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
	let p = palette(ui);
	wide_button(
		ui,
		label,
		None,
		p.accent,
		Stroke::NONE,
		p.accent_text,
		false,
	)
}
pub fn primary_icon_button(
	ui: &mut egui::Ui,
	icon: crate::icons::Icon,
	label: &str,
) -> egui::Response {
	let p = palette(ui);
	wide_button(
		ui,
		label,
		Some(icon),
		p.accent,
		Stroke::NONE,
		p.accent_text,
		false,
	)
}

pub(crate) fn fitting_primary_icon_button(
	ui: &mut egui::Ui,
	icon: crate::icons::Icon,
	label: &str,
) -> egui::Response {
	let p = palette(ui);
	wide_button(
		ui,
		label,
		Some(icon),
		p.accent,
		Stroke::NONE,
		p.accent_text,
		true,
	)
}
pub fn positive_icon_button(
	ui: &mut egui::Ui,
	icon: crate::icons::Icon,
	label: &str,
) -> egui::Response {
	let p = palette(ui);
	wide_button(
		ui,
		label,
		Some(icon),
		p.positive,
		Stroke::NONE,
		Color32::WHITE,
		false,
	)
}
pub fn secondary_icon_button(
	ui: &mut egui::Ui,
	icon: crate::icons::Icon,
	label: &str,
) -> egui::Response {
	let p = palette(ui);
	wide_button(
		ui,
		label,
		Some(icon),
		Color32::TRANSPARENT,
		Stroke::new(1.0, p.border),
		p.text_strong,
		false,
	)
}
pub fn secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
	let p = palette(ui);
	wide_button(
		ui,
		label,
		None,
		p.raised,
		Stroke::new(1.0, p.border),
		p.text_strong,
		false,
	)
}
pub fn secondary_button_width(ui: &egui::Ui, label: &str, min: f32) -> f32 {
	let p = palette(ui);
	let label = crate::i18n::translate_if_key(label);
	let text = ui
		.painter()
		.layout_no_wrap(
			label,
			FontId::new(
				15.0,
				ink_family(ui, Weight::Medium, p.text_strong, p.raised),
			),
			p.text_strong,
		)
		.size()
		.x;
	(text + 48.0).max(min)
}
fn paint_button_surface(ui: &egui::Ui, response: &egui::Response, rect: egui::Rect, fill: Color32, stroke: Stroke) {
	let painter = ui.painter();
	if built_in_glass() {
		let glow = ui.ctx().animate_bool(response.id.with("glass"), response.hovered());
		let radius = (rect.height() * 0.46) as u8;
		painter.rect(rect, radius, fill, stroke, egui::StrokeKind::Inside);
		painter.rect_stroke(rect, radius, Stroke::new(1.0, Color32::from_white_alpha((65.0 + glow * 95.0) as u8)), egui::StrokeKind::Inside);
		let cap = rect.shrink(2.0);
		painter.with_clip_rect(cap.with_max_y(cap.center().y)).rect_filled(cap, radius.saturating_sub(2), Color32::from_white_alpha((16.0 + glow * 22.0) as u8));
	} else {
		painter.rect(rect, 8, fill, stroke, egui::StrokeKind::Inside);
	}
}

fn wide_button(
	ui: &mut egui::Ui,
	label: &str,
	icon: Option<crate::icons::Icon>,
	fill: Color32,
	stroke: Stroke,
	text: Color32,
	fit_content: bool,
) -> egui::Response {
	let label = crate::i18n::translate_if_key(label);
	let p = palette(ui);
	let enabled = ui.is_enabled();
	let icon_size: f32 = if icon.is_some() { 20.0 } else { 0.0 };
	let gap = if icon.is_some() { 10.0 } else { 0.0 };
	let available = ui.available_width();
	let chrome = icon_size + gap + 24.0;
	let max_label_width = (available - chrome).max(0.0);
	let fitted = fit_content.then(|| {
		let mut job = egui::text::LayoutJob::simple_singleline(
			label.clone(),
			FontId::new(15.0, ink_family(ui, Weight::Medium, text, fill)),
			Color32::PLACEHOLDER,
		);
		job.wrap = egui::text::TextWrapping::truncate_at_width(max_label_width);
		ui.fonts_mut(|fonts| fonts.layout_job(job))
	});
	let width = fitted.as_ref().map_or(available, |galley| {
		(galley.size().x + chrome).min(available)
	});
	let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 44.0), egui::Sense::click());
	response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &label));
	let fill = if !enabled {
		fill.gamma_multiply(0.5)
	} else if response.is_pointer_button_down_on() {
		fill.gamma_multiply(0.85)
	} else if response.hovered() {
		fill.linear_multiply(1.12)
	} else {
		fill
	};
	let text = if enabled {
		text
	} else {
		text.gamma_multiply(0.6)
	};
	let painter = ui.painter();
	paint_button_surface(ui, &response, rect, fill, stroke);
	if response.has_focus() {
		painter.rect_stroke(
			rect.expand(2.0),
			10,
			Stroke::new(2.0, p.accent),
			egui::StrokeKind::Outside,
		);
	}
	let galley = fitted.unwrap_or_else(|| {
		painter.layout_no_wrap(
			label.clone(),
			FontId::new(15.0, ink_family(ui, Weight::Medium, text, fill)),
			text,
		)
	});
	let show_label = !fit_content || (max_label_width > 0.0 && galley.size().x <= max_label_width);
	let label_needs_tooltip = fit_content && (!show_label || galley.elided);
	let icon_size = if fit_content {
		icon_size.min(rect.width())
	} else {
		icon_size
	};
	let total = icon_size
		+ if show_label {
			gap + galley.size().x
		} else {
			0.0
		};
	let mut x = rect.center().x - total * 0.5;
	let clipped;
	let painter = if fit_content {
		clipped = painter.with_clip_rect(rect);
		&clipped
	} else {
		painter
	};
	if let Some(icon) = icon {
		let icon_rect = egui::Rect::from_center_size(
			egui::pos2(x + icon_size * 0.5, rect.center().y),
			egui::Vec2::splat(icon_size),
		);
		crate::icons::paint(painter, icon, icon_rect, text);
		x += icon_size + gap;
	}
	if show_label {
		painter.galley(
			egui::pos2(x, rect.center().y - galley.size().y * 0.5),
			galley,
			text,
		);
	}
	if enabled && response.hovered() {
		ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
	}
	if enabled && label_needs_tooltip {
		response.on_hover_text(label)
	} else {
		response
	}
}
fn fallback_avatar_color(name: &str) -> Color32 {
	const COLORS: [u32; 5] = [DEFAULT_PRIMARY_RGB, 0x6b7a94, 0x2fb87a, 0xe8a33d, 0xef5561];
	let hash = name
		.bytes()
		.fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
	rgb(COLORS[(hash % COLORS.len() as u32) as usize])
}
pub fn avatar(ui: &mut egui::Ui, name: &str, size: f32) -> egui::Response {
	let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
	paint_avatar(ui, name, size, rect);
	response.on_hover_text(name)
}
pub fn paint_avatar(ui: &egui::Ui, name: &str, size: f32, rect: egui::Rect) {
	let initials: String = name
		.split_whitespace()
		.take(2)
		.filter_map(|part| part.chars().find(|c| c.is_alphanumeric()))
		.flat_map(char::to_uppercase)
		.take(2)
		.collect();
	ui.painter()
		.circle_filled(rect.center(), size * 0.5, fallback_avatar_color(name));
	ui.painter().text(
		rect.center(),
		egui::Align2::CENTER_CENTER,
		initials,
		FontId::new(size * 0.36, semibold_family(ui.ctx())),
		Color32::WHITE,
	);
}
pub fn account_row(ui: &mut egui::Ui, name: &str, handle: &str) -> egui::Response {
	account_row_with_remove(ui, name, handle, false).0
}

pub fn account_row_with_remove(
	ui: &mut egui::Ui,
	name: &str,
	handle: &str,
	removable: bool,
) -> (egui::Response, Option<egui::Response>) {
	let p = palette(ui);
	let (rect, response) =
		ui.allocate_exact_size(egui::vec2(ui.available_width(), 54.0), egui::Sense::click());
	let enabled = ui.is_enabled();
	let hot = enabled && (response.hovered() || response.has_focus());
	if ui.is_rect_visible(rect) {
		let fill = if hot {
			row_highlight(ui, p.raised, 1.0)
		} else {
			p.raised
		};
		let border = if hot {
			p.accent.gamma_multiply(0.7)
		} else {
			p.border
		};
		ui.painter().rect(
			rect,
			12,
			if enabled {
				fill
			} else {
				fill.gamma_multiply(0.6)
			},
			Stroke::new(1.0, border),
			egui::StrokeKind::Inside,
		);
		let avatar = egui::Rect::from_center_size(
			egui::pos2(rect.left() + 30.0, rect.center().y),
			egui::Vec2::splat(34.0),
		);
		paint_avatar(ui, name, 34.0, avatar);
		let text = egui::Rect::from_min_max(
			egui::pos2(rect.left() + 58.0, rect.top() + 8.0),
			egui::pos2(rect.right() - 34.0, rect.bottom() - 8.0),
		);
		ui.scope_builder(egui::UiBuilder::new().max_rect(text), |ui| {
			ui.spacing_mut().item_spacing.y = 1.0;
			ui.add(
				egui::Label::new(medium(ui, name, 15.0).color(p.text_strong))
					.truncate()
					.selectable(false),
			);
			ui.add(
				egui::Label::new(RichText::new(handle).size(12.5).color(p.muted))
					.truncate()
					.selectable(false),
			);
		});
		if !removable {
			crate::icons::paint(
				ui.painter(),
				crate::icons::Icon::ChevronRight,
				egui::Rect::from_center_size(
					egui::pos2(rect.right() - 22.0, rect.center().y),
					egui::Vec2::splat(16.0),
				),
				if hot { p.text } else { p.muted },
			);
		}
		if response.has_focus() {
			ui.painter().rect_stroke(
				rect.expand(2.0),
				14,
				Stroke::new(2.0, p.accent),
				egui::StrokeKind::Outside,
			);
		}
	}
	response.widget_info(|| {
		egui::WidgetInfo::labeled(egui::Role::Button, enabled, format!("{name} {handle}"))
	});
	let remove = removable.then(|| {
		let bin = egui::Rect::from_center_size(
			egui::pos2(rect.right() - 22.0, rect.center().y),
			egui::Vec2::splat(28.0),
		);
		let remove = ui.interact(bin, response.id.with("remove"), egui::Sense::click());
		if ui.is_rect_visible(rect) {
			let over = enabled && (remove.hovered() || remove.has_focus());
			if over {
				ui.painter()
					.circle_filled(bin.center(), 14.0, p.danger.gamma_multiply(0.16));
			}
			crate::icons::paint(
				ui.painter(),
				crate::icons::Icon::Close,
				bin.shrink(8.0),
				if over { p.danger } else { p.muted },
			);
		}
		remove.widget_info(|| {
			egui::WidgetInfo::labeled(
				egui::Role::Button,
				enabled,
				format!(
					"{} {name}",
					crate::i18n::translate("design-account-row-with-remove-forget")
				),
			)
		});
		remove.on_hover_text(crate::i18n::translate(
			"design-account-row-with-remove-forget-this-account-on-this-device",
		))
	});
	(response, remove)
}

pub fn disclosure(ui: &mut egui::Ui, label: &str, open: bool) -> egui::Response {
	let label = crate::i18n::translate_if_key(label);
	let p = palette(ui);
	let (rect, response) =
		ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
	if ui.is_rect_visible(rect) {
		if response.hovered() || response.has_focus() {
			ui.painter().rect_filled(rect, 8, p.hover);
		}
		let icon = if open {
			crate::icons::Icon::ChevronDown
		} else {
			crate::icons::Icon::ChevronRight
		};
		crate::icons::paint(
			ui.painter(),
			icon,
			egui::Rect::from_center_size(
				egui::pos2(rect.left() + 13.0, rect.center().y),
				egui::Vec2::splat(14.0),
			),
			p.muted,
		);
		ui.painter().text(
			egui::pos2(rect.left() + 30.0, rect.center().y),
			egui::Align2::LEFT_CENTER,
			&label,
			FontId::new(13.0, medium_family(ui.ctx())),
			if response.hovered() {
				p.text_strong
			} else {
				p.text
			},
		);
	}
	response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
	response
}

pub fn presence_dot(ui: &egui::Ui, rect: egui::Rect, status: &str, ring: Color32) {
	let radius = (rect.width() * 0.16).clamp(4.0, 8.0);
	let center = rect.right_bottom() - egui::vec2(radius + 0.5, radius + 0.5);
	crate::profiles::paint_status(ui.painter(), center, radius, status, false, (ring, 2.0));
}

const ROLE_MENTION_ALPHA: u8 = 38;

pub(crate) fn role_mention_fill(rgb: u32, panel: Color32) -> (Color32, Color32) {
	let tint = Color32::from_rgba_unmultiplied(
		(rgb >> 16) as u8,
		(rgb >> 8) as u8,
		rgb as u8,
		ROLE_MENTION_ALPHA,
	);
	(tint, panel.blend(tint))
}

pub fn role_name_color(rgb: u32, background: Color32, fallback: Color32) -> Color32 {
	let role = Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
	if contrast(role, background) >= 4.5 {
		return role;
	}
	let hsva = egui::ecolor::Hsva::from_srgb([role.r(), role.g(), role.b()]);
	let lighten = luminance(fallback) >= luminance(background);
	let paint = |value: f32, saturation: f32| {
		let [r, g, b] = egui::ecolor::Hsva {
			h: hsva.h,
			s: saturation,
			v: value,
			a: 1.0,
		}
		.to_srgb();
		Color32::from_rgb(r, g, b)
	};
	let found = if lighten {
		closest_readable(hsva.v, 1.0, false, background, |value| paint(value, hsva.s))
			.or_else(|| closest_readable(0.0, hsva.s, true, background, |sat| paint(1.0, sat)))
	} else {
		// Value 0 is black at every saturation, so a light background only moves value.
		closest_readable(0.0, hsva.v, true, background, |value| paint(value, hsva.s))
	};
	found.unwrap_or(fallback)
}

fn closest_readable(
	mut low: f32,
	mut high: f32,
	keep_high: bool,
	background: Color32,
	mut sample: impl FnMut(f32) -> Color32,
) -> Option<Color32> {
	let passes = |color: Color32| contrast(color, background) >= 4.5;
	let extreme = sample(if keep_high { low } else { high });
	if !passes(extreme) {
		return None;
	}
	for _ in 0..12 {
		let mid = (low + high) * 0.5;
		if keep_high {
			if passes(sample(mid)) {
				low = mid;
			} else {
				high = mid;
			}
		} else if passes(sample(mid)) {
			high = mid;
		} else {
			low = mid;
		}
	}
	let chosen = sample(if keep_high { low } else { high });
	if passes(chosen) {
		Some(chosen)
	} else {
		Some(extreme)
	}
}
pub(crate) fn luminance(c: Color32) -> f32 {
	let channel = |v: u8| {
		let v = v as f32 / 255.0;
		if v <= 0.03928 {
			v / 12.92
		} else {
			((v + 0.055) / 1.055).powf(2.4)
		}
	};
	0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}
pub(crate) fn contrast(a: Color32, b: Color32) -> f32 {
	let (l1, l2) = (luminance(a) + 0.05, luminance(b) + 0.05);
	l1.max(l2) / l1.min(l2)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn tall_single_line_fields_center_their_text() {
		let ctx = egui::Context::default();
		let mut field = egui::Rect::NOTHING;
		let output = ctx.run_ui(Default::default(), |ui| {
			field = ui
				.add_sized(
					[200.0, 60.0],
					egui::TextEdit::singleline(&mut String::new()).hint_text("Search"),
				)
				.rect;
		});
		fn text(shape: &egui::Shape) -> Option<egui::Rect> {
			match shape {
				egui::Shape::Text(text) => Some(text.galley.rect.translate(text.pos.to_vec2())),
				egui::Shape::Vec(shapes) => shapes.iter().find_map(text),
				_ => None,
			}
		}
		let hint = output.shapes.iter().find_map(|s| text(&s.shape)).unwrap();
		output.drop_without_applying_deltas();
		assert!(
			(hint.center().y - field.center().y).abs() <= 1.0,
			"{hint:?} in {field:?}"
		);
	}

	#[test]
	fn left_rounded_surface_paints_exactly_one_coat() {
		let fill = Color32::from_rgba_unmultiplied(24, 24, 27, 178);
		let notch = Color32::from_rgba_unmultiplied(14, 14, 16, 178);
		let rect = egui::Rect::from_min_max(egui::pos2(64.0, 36.0), egui::pos2(300.0, 740.0));
		for pixels_per_point in [1.0, 1.25, 1.5] {
			let mesh = left_rounded_mesh(rect, 8.0, pixels_per_point, fill, notch);
			// Both left corners, with a margin on the rail and title-bar sides.
			for (top, bottom) in [(32.0, 48.0), (728.0, 744.0)] {
				let rows = (top * pixels_per_point) as u32..(bottom * pixels_per_point) as u32;
				for y in rows {
					for x in (60.0 * pixels_per_point) as u32..(80.0 * pixels_per_point) as u32 {
						// Nudged off shared edges, like the rasteriser's fill rule.
						let point =
							egui::pos2(x as f32 + 0.5007, y as f32 + 0.5011) / pixels_per_point;
						let mut alpha = 0.0f32;
						for triangle in mesh.indices.chunks(3) {
							let [a, b, c] = [0, 1, 2].map(|i| &mesh.vertices[triangle[i] as usize]);
							let edge = |p: egui::Pos2, q: egui::Pos2| {
								(q.x - p.x) * (point.y - p.y) - (q.y - p.y) * (point.x - p.x)
							};
							let sides =
								[edge(a.pos, b.pos), edge(b.pos, c.pos), edge(c.pos, a.pos)];
							if sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0) {
								let coat = f32::from(a.color.a()) / 255.0;
								alpha += coat * (1.0 - alpha);
							}
						}
						let expected = if rect.contains(point) {
							178.0 / 255.0
						} else {
							0.0
						};
						assert!(
							(alpha - expected).abs() < 1e-3,
							"pixel ({x}, {y}) at {pixels_per_point}x has coat {alpha}, expected {expected}"
						);
					}
				}
			}
		}
	}

	#[test]
	fn stage_fill_is_readable_in_light_and_dark_themes() {
		let mut checked_light = false;
		let mut checked_dark = false;
		for dark in [false, true] {
			for variant in Variant::ALL {
				let pal = opaque_surfaces(builtin_colors(dark, variant));
				for bright_backdrop in [false, true] {
					let backdrop = stage_backdrop_palette(&pal, bright_backdrop);
					let fill = stage_fill_for(pal.chat.to_opaque(), backdrop);
					assert_eq!(
						fill.a(),
						(255 * 75 / 100) as u8,
						"75% opacity for {variant:?} dark={dark}"
					);
					let composite = backdrop.blend(fill);
					assert!(
						contrast(STAGE_TEXT, composite) >= 4.5,
						"stage text on {variant:?} dark={dark} bright={bright_backdrop}: {composite:?}"
					);
					assert!(
						contrast(STAGE_MUTED, composite) >= 4.5,
						"muted text on {variant:?} dark={dark} bright={bright_backdrop}: {composite:?}"
					);
				}
				if dark {
					checked_dark = true;
				} else {
					checked_light = true;
				}
			}
		}
		assert!(checked_light && checked_dark, "both modes covered");
		// A light chat over black gradient stops still judges the painted chat surface.
		let mut mixed = opaque_surfaces(builtin_colors(false, Variant::Standard));
		mixed.backdrop = Some([Color32::BLACK, Color32::BLACK]);
		let backdrop = stage_backdrop_palette(&mixed, false);
		let fill = stage_fill_for(mixed.chat.to_opaque(), backdrop);
		let composite = backdrop.blend(fill);
		assert!(contrast(STAGE_TEXT, composite) >= 4.5);
		assert!(contrast(STAGE_MUTED, composite) >= 4.5);
		// A dark chat that already passes keeps its hue untouched.
		let dark = rgb(0x18181b);
		assert_eq!(stage_fill_for(dark, dark).to_opaque(), dark);
	}

	#[test]
	fn role_name_color_keeps_hue_while_meeting_contrast() {
		let chat = Color32::from_rgb(0x16, 0x16, 0x17);
		let text = Color32::from_rgb(0xED, 0xED, 0xEF);
		let hsv = |color: Color32| egui::ecolor::Hsva::from_srgb([color.r(), color.g(), color.b()]);
		let hue_delta = |left: f32, right: f32| {
			let delta = (left - right).abs();
			delta.min(1.0 - delta)
		};

		// A dark red that fails on the chat surface stays red instead of mixing toward white.
		let raw_red = Color32::from_rgb(0xBD, 0x20, 0x2A);
		let red = role_name_color(0x00BD_202A, chat, text);
		assert!(super::contrast(red, chat) >= 4.5);
		let (raw, lifted) = (hsv(raw_red), hsv(red));
		assert!(
			lifted.s + 0.05 >= raw.s,
			"saturation {:.3} fell away from {:.3}",
			lifted.s,
			raw.s
		);
		assert!(hue_delta(lifted.h, raw.h) < 0.03);

		// An already readable pink is left alone, so it does not collapse into the red.
		assert_eq!(
			role_name_color(0x00FF_7C7C, chat, text),
			Color32::from_rgb(0xFF, 0x7C, 0x7C)
		);

		// Full-value blue cannot clear a dark surface. Desaturate, but stay blue.
		let blue = role_name_color(0x0000_00FF, chat, text);
		assert!(super::contrast(blue, chat) >= 4.5);
		let blue_hsv = hsv(blue);
		assert!(hue_delta(blue_hsv.h, hsv(Color32::BLUE).h) < 0.03);
		assert!(blue_hsv.s > 0.2, "blue saturation {:.3}", blue_hsv.s);
		assert!(blue.b() > blue.r() && blue.b() > blue.g());

		// Light surfaces darken along the same hue.
		let pale = role_name_color(0x00FF_7C7C, Color32::WHITE, Color32::BLACK);
		assert!(super::contrast(pale, Color32::WHITE) >= 4.5);
		let (pink, darkened) = (hsv(Color32::from_rgb(0xFF, 0x7C, 0x7C)), hsv(pale));
		assert!(darkened.v < pink.v);
		assert!(darkened.s + 0.08 >= pink.s);
		assert!(hue_delta(darkened.h, pink.h) < 0.03);
	}

	#[test]
	fn role_mention_text_needs_the_composited_pill() {
		let panel = Color32::from_rgb(0x18, 0x18, 0x1b);
		let fallback = Color32::from_rgb(0xBC, 0xD9, 0xFF);
		let rgb = 0x00BD_202A;
		let (tint, surface) = role_mention_fill(rgb, panel);
		assert!(tint.a() < 255);
		assert_ne!(surface, panel);
		let on_pill = role_name_color(rgb, surface, fallback);
		let on_panel = role_name_color(rgb, panel, fallback);
		assert!(super::contrast(on_pill, surface) >= 4.5);
		assert!(
			super::contrast(on_panel, surface) < 4.5,
			"checking the bare panel already cleared the pill"
		);
	}

	#[test]
	fn solid_badges_use_discord_red_unless_the_theme_changed_danger() {
		for variant in Variant::ALL {
			let dark = builtin_colors(true, variant);
			assert_eq!(dark.badge_fill(), BADGE_RED, "{variant:?}");
			// Red text keeps its lighter, readable shade.
			assert_eq!(dark.danger, DARK_DANGER);
		}
		let light = builtin_colors(false, Variant::Standard);
		assert_eq!(light.badge_fill(), light.danger);
		let mut custom = builtin_colors(true, Variant::Standard);
		custom.danger = rgb(0x00ff00);
		assert_eq!(custom.badge_fill(), custom.danger);
	}

	#[test]
	fn see_through_windows_have_no_solid_lines_or_controls() {
		let ctx = egui::Context::default();
		for transparency in [0, 60] {
			set_window_effects(true, transparency, 0);
			let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
				frost_controls(ui);
				let see_through = transparency > 0;
				let visuals = ui.visuals();
				assert_eq!(palette(ui).border.a() < 255, see_through);
				assert_eq!(visuals.widgets.inactive.weak_bg_fill.a() < 255, see_through);
				// Only the idle resize stroke frosts. Hovered/dragged glyph strokes (the
				// add-reaction pill reads them) stay opaque; the resize line itself
				// takes the faint overlay from `resize_line_edge` instead.
				assert_eq!(
					visuals.widgets.noninteractive.bg_stroke.color.a() < 255,
					see_through
				);
				assert_eq!(visuals.widgets.hovered.fg_stroke.color.a(), 255);
				assert_eq!(visuals.widgets.active.fg_stroke.color.a(), 255);
				let (idle_line, hot_line) = resize_line_edge(ui);
				// No idle separator in any theme; hover/drag is the dark/light overlay.
				assert_eq!(idle_line, Stroke::NONE);
				let overlay = if ui.visuals().dark_mode {
					Color32::from_white_alpha(26)
				} else {
					Color32::from_black_alpha(26)
				};
				assert_eq!(hot_line, Stroke::new(1.0, overlay));
				egui::Area::new(egui::Id::unique("popup")).show(ui.ctx(), |ui| {
					assert_eq!(palette(ui).border.a(), 255);
					assert_eq!(ui.visuals().widgets.inactive.weak_bg_fill.a(), 255);
				});
			});
			output.textures_delta.clear();
		}
		set_window_effects(false, 15, 50);
	}

	#[test]
	fn compositing_surfaces_preserves_custom_border_alpha() {
		let authored = extensions::ThemePalette {
			colors: [
				("base".into(), "#0c3658".into()),
				("raised".into(), "#762438".into()),
				("border".into(), "#ffffff60".into()),
			]
			.into(),
			..Default::default()
		};
		let themed = recolor(
			builtin_colors(true, Variant::Ember),
			extension_palette(&authored).unwrap(),
		);
		let border = themed.border;
		assert_eq!(opaque_surfaces(themed).border, border);
	}

	#[test]
	fn presets_follow_light_and_dark_with_readable_text_and_keys_round_trip() {
		for variant in Variant::ALL {
			assert_eq!(Variant::from_key(variant.key()), Some(variant));
			for dark in [true, false] {
				let p = colors(dark, variant);
				assert_eq!(p.canvas, p.chat);
				assert_eq!(p.surface, p.sidebar);
				// Following the preference is the point: no preset may stay dark in light mode.
				let on_chat = control_colors(dark, variant);
				assert_eq!(
					luminance(on_chat.text) > luminance(on_chat.chat),
					dark,
					"{variant:?} dark={dark}"
				);
				if let Some(stops) = p.backdrop {
					for stop in stops {
						for surface in [p.base, p.sidebar, p.chat] {
							let surface = stop.blend(surface);
							assert!(
								contrast(p.text, surface) >= 4.5,
								"{variant:?} dark={dark} body text on {surface:?}"
							);
							assert!(
								contrast(p.muted, surface) >= if dark { 3.0 } else { 4.5 },
								"{variant:?} dark={dark} muted text on {surface:?}"
							);
						}
					}
				} else {
					assert!(contrast(p.text, p.chat) >= 7.0, "{variant:?} body text");
					assert!(
						contrast(p.muted, p.sidebar) >= 4.5,
						"{variant:?} muted text"
					);
					assert!(
						contrast(p.accent_text, p.accent) >= 4.5,
						"{variant:?} accent text"
					);
				}
			}
		}
		assert_eq!(Variant::from_key("nonsense"), None);
		assert_eq!(Variant::from_u8(200), Variant::Standard);

		{
			for variant in Variant::ALL {
				for dark in [false, true] {
					let base = colors(dark, variant);
					let popup = opaque_surfaces(base);
					for surface in [
						popup.base,
						popup.sidebar,
						popup.chat,
						popup.raised,
						popup.canvas,
						popup.surface,
					] {
						assert_eq!(surface.a(), 255);
					}
					assert_eq!(popup.text, base.text);
				}
			}
		}
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Channel {
	#[default]
	Stable,
	Nightly,
	Dev,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Build {
	pub channel: Channel,
	pub version: &'static str,
}
pub fn build_badge(ui: &mut egui::Ui, build: Build) -> Option<egui::Response> {
	let (label, hint, stops) = match build.channel {
		Channel::Stable => return None,
		Channel::Nightly => (
			"NIGHTLY",
			"Nightly build from the latest main. Unofficial client; live compatibility is unverified.",
			[rgb(DEFAULT_PRIMARY_RGB), rgb(0x7bd0ff)],
		),
		Channel::Dev => (
			"DEV",
			"Local development build. Unofficial client; live compatibility is unverified.",
			[rgb(0xe8a33d), rgb(0xe8590c)],
		),
	};
	let font = FontId::new(10.0, semibold_family(ui.ctx()));
	let title = ui
		.painter()
		.layout_no_wrap(label.to_owned(), font, Color32::WHITE);
	let version = (!build.version.is_empty()).then(|| {
		ui.painter().layout_no_wrap(
			format!("v{}", build.version),
			FontId::monospace(10.0),
			Color32::from_white_alpha(210),
		)
	});
	const HEIGHT: f32 = 20.0;
	const PAD: f32 = 8.0;
	const GLYPH: f32 = 12.0;
	let width = PAD
		+ GLYPH
		+ 5.0
		+ title.size().x
		+ version.as_ref().map_or(0.0, |v| 13.0 + v.size().x)
		+ PAD;
	let (rect, response) = ui.allocate_exact_size(egui::vec2(width, HEIGHT), egui::Sense::hover());
	let painter = ui.painter();
	let radius = HEIGHT / 2.0;
	// Soft glow, then a pill whose caps carry the gradient end colours.
	painter.rect_filled(
		rect.expand(3.0),
		radius + 3.0,
		stops[0].gamma_multiply(0.14),
	);
	painter.rect_filled(
		rect.expand(1.0),
		radius + 1.0,
		stops[0].gamma_multiply(0.22),
	);
	let left = egui::pos2(rect.left() + radius, rect.center().y);
	let right = egui::pos2(rect.right() - radius, rect.center().y);
	painter.circle_filled(left, radius, stops[0]);
	painter.circle_filled(right, radius, stops[1]);
	let mut mesh = egui::Mesh::default();
	mesh.colored_vertex(egui::pos2(left.x, rect.top()), stops[0]);
	mesh.colored_vertex(egui::pos2(right.x, rect.top()), stops[1]);
	mesh.colored_vertex(egui::pos2(right.x, rect.bottom()), stops[1]);
	mesh.colored_vertex(egui::pos2(left.x, rect.bottom()), stops[0]);
	mesh.add_triangle(0, 1, 2);
	mesh.add_triangle(0, 2, 3);
	painter.add(egui::Shape::mesh(mesh));
	// Top highlight line for a glassy edge.
	painter.line_segment(
		[
			egui::pos2(rect.left() + radius, rect.top() + 1.0),
			egui::pos2(rect.right() - radius, rect.top() + 1.0),
		],
		Stroke::new(1.0, Color32::from_white_alpha(56)),
	);
	let glyph = egui::Rect::from_center_size(
		egui::pos2(rect.left() + PAD + GLYPH / 2.0, rect.center().y),
		egui::Vec2::splat(GLYPH),
	);
	match build.channel {
		Channel::Nightly => {
			// Crescent moon: a white disc with a pill-coloured bite.
			painter.circle_filled(glyph.center(), 4.6, Color32::WHITE);
			painter.circle_filled(glyph.center() + egui::vec2(2.4, -1.8), 4.0, stops[0]);
		}
		Channel::Dev | Channel::Stable => {
			// Code chevrons: < >
			let s = Stroke::new(1.5, Color32::WHITE);
			let c = glyph.center();
			painter.line_segment([c + egui::vec2(-1.5, -3.5), c + egui::vec2(-4.5, 0.0)], s);
			painter.line_segment([c + egui::vec2(-4.5, 0.0), c + egui::vec2(-1.5, 3.5)], s);
			painter.line_segment([c + egui::vec2(1.5, -3.5), c + egui::vec2(4.5, 0.0)], s);
			painter.line_segment([c + egui::vec2(4.5, 0.0), c + egui::vec2(1.5, 3.5)], s);
		}
	}
	let mut x = glyph.right() + 5.0;
	painter.galley(
		egui::pos2(x, rect.center().y - title.size().y / 2.0),
		title.clone(),
		Color32::WHITE,
	);
	x += title.size().x;
	if let Some(version) = version {
		x += 6.0;
		painter.line_segment(
			[
				egui::pos2(x, rect.top() + 5.0),
				egui::pos2(x, rect.bottom() - 5.0),
			],
			Stroke::new(1.0, Color32::from_white_alpha(90)),
		);
		x += 7.0;
		painter.galley(
			egui::pos2(x, rect.center().y - version.size().y / 2.0),
			version,
			Color32::WHITE,
		);
	}
	Some(response.on_hover_text(hint))
}

pub fn blur_control(ui: &mut egui::Ui, label: &str, hint: &str, blur: &mut u8) -> egui::Response {
	let mut on = *blur > 0;
	let response = switch(ui, label, Some(hint), &mut on);
	if response.changed() {
		*blur = if on { 50 } else { 0 };
	}
	response
}

pub fn switch(
	ui: &mut egui::Ui,
	label: &str,
	description: Option<&str>,
	enabled: &mut bool,
) -> egui::Response {
	let label = crate::i18n::translate_if_key(label);
	let description = description.map(crate::i18n::translate_if_key);
	let p = palette(ui);
	let width = ui.available_width();
	let text_width = (width - 64.0).max(80.0);
	let title = ui.painter().layout(
		label.to_owned(),
		FontId::new(15.0, medium_family(ui.ctx())),
		p.text_strong,
		text_width,
	);
	let detail = description.map(|text| {
		ui.painter().layout(
			text.to_owned(),
			FontId::proportional(13.0),
			p.muted,
			text_width,
		)
	});
	let text_height = title.size().y + detail.as_ref().map_or(0.0, |d| d.size().y + 4.0);
	let (rect, mut response) = ui.allocate_exact_size(
		egui::vec2(width, text_height.max(24.0) + 16.0),
		egui::Sense::click(),
	);
	if response.clicked() {
		*enabled = !*enabled;
		response.mark_changed();
	}
	response.widget_info(|| {
		egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *enabled, &label)
	});
	let painter = ui.painter();
	let mut y = rect.top() + 8.0;
	painter.galley(egui::pos2(rect.left(), y), title.clone(), p.text_strong);
	y += title.size().y + 4.0;
	if let Some(detail) = detail {
		painter.galley(egui::pos2(rect.left(), y), detail, p.muted);
	}
	let pill = egui::Rect::from_center_size(
		egui::pos2(rect.right() - 20.0, rect.top() + 8.0 + title.size().y / 2.0),
		egui::vec2(40.0, 24.0),
	);
	// The knob slides and the track tints over `animation_time`; settled switches are static.
	let on = ui.ctx().animate_bool_with_time_and_easing(
		response.id.with("switch"),
		*enabled,
		ui.style().animation_time * 1.25,
		egui::emath::easing::cubic_out,
	);
	let frosted = liquid(ui) && ui.visuals().dark_mode && crate::settings_page::active();
	let mut fill = if frosted {
		rgb(0x474866).lerp_to_gamma(rgb(0xf2f1ff), on)
	} else { p.base.lerp_to_gamma(p.accent, on) };
	if !ui.is_enabled() {
		fill = fill.gamma_multiply(0.4);
	}
	painter.rect_filled(pill, 12, fill);
	painter.rect_stroke(
		pill,
		12,
		Stroke::new(1.0, p.border.lerp_to_gamma(fill, on)),
		egui::StrokeKind::Inside,
	);
	let knob = egui::pos2(
		egui::lerp((pill.left() + 12.0)..=(pill.right() - 12.0), on),
		pill.center().y,
	);
	if frosted {
		painter.circle_filled(knob + egui::vec2(0.0, 1.0), 9.5, Color32::from_black_alpha(55));
		painter.circle_filled(knob, 9.0, Color32::WHITE.lerp_to_gamma(rgb(0x302a63), on));
		painter.circle_filled(knob - egui::vec2(2.0, 3.0), 3.5, Color32::from_white_alpha(33));
	} else { painter.circle_filled(knob, 9.0, Color32::WHITE); }
	if response.has_focus() {
		painter.rect_stroke(
			pill.expand(3.0),
			15,
			Stroke::new(2.0, p.accent),
			egui::StrokeKind::Outside,
		);
	}
	response
}

pub const BUTTON_HEIGHT: f32 = 38.0;
pub const SELECT_HEIGHT: f32 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonKind {
	Primary,
	Danger,
	Neutral,
	Outline,
}

pub fn button(ui: &mut egui::Ui, label: &str, kind: ButtonKind) -> egui::Response {
	sized_button(ui, label, kind, false)
}

pub fn full_width_button(ui: &mut egui::Ui, label: &str, kind: ButtonKind) -> egui::Response {
	sized_button(ui, label, kind, true)
}

fn sized_button(ui: &mut egui::Ui, label: &str, kind: ButtonKind, full: bool) -> egui::Response {
	let label = crate::i18n::translate_if_key(label);
	let p = palette(ui);
	let (fill, stroke, text) = match kind {
		ButtonKind::Primary => (p.accent, Stroke::NONE, p.accent_text),
		ButtonKind::Danger => (p.danger, Stroke::NONE, Color32::WHITE),
		ButtonKind::Neutral => (Color32::TRANSPARENT, Stroke::NONE, p.text),
		ButtonKind::Outline => (
			Color32::TRANSPARENT,
			Stroke::new(1.0, p.border),
			p.text_strong,
		),
	};
	let enabled = ui.is_enabled();
	// A disabled label is dimmed with its fill, so the family follows the colours as painted.
	let fill = if enabled {
		fill
	} else {
		fill.gamma_multiply(0.4)
	};
	let text = if enabled {
		text
	} else {
		text.gamma_multiply(0.5)
	};
	let font = FontId::new(14.0, ink_family(ui, Weight::Medium, text, fill));
	let galley = ui
		.painter()
		.layout_no_wrap(label.to_owned(), font, Color32::WHITE);
	let width = if full {
		ui.available_width()
	} else {
		(galley.size().x + 32.0).max(if kind == ButtonKind::Neutral {
			72.0
		} else {
			92.0
		})
	};
	let (rect, response) =
		ui.allocate_exact_size(egui::vec2(width, BUTTON_HEIGHT), egui::Sense::click());
	response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label));
	let hot = response.hovered() || response.has_focus();
	let fill = if !enabled {
		fill
	} else if response.is_pointer_button_down_on() {
		fill.gamma_multiply(0.82)
	} else if hot {
		match kind {
			ButtonKind::Neutral | ButtonKind::Outline => p.hover,
			_ => fill.linear_multiply(1.1),
		}
	} else {
		fill
	};
	let painter = ui.painter();
	paint_button_surface(ui, &response, rect, fill, stroke);
	if response.has_focus() {
		painter.rect_stroke(
			rect.expand(2.0),
			10,
			Stroke::new(2.0, p.accent),
			egui::StrokeKind::Outside,
		);
	}
	painter.galley_with_override_text_color(
		rect.center() - galley.size() * 0.5,
		galley.clone(),
		text,
	);
	response
}

pub fn label(ui: &mut egui::Ui, text: &str) -> egui::Response {
	let text = crate::i18n::translate_if_key(text);
	let colors = palette(ui);
	let response = ui.label(eyebrow(ui, text, colors.muted));
	ui.add_space(6.0);
	response
}

pub fn hint(ui: &mut egui::Ui, text: &str) {
	let text = crate::i18n::translate_if_key(text);
	let colors = palette(ui);
	ui.add_space(4.0);
	ui.add(egui::Label::new(RichText::new(text).size(12.0).color(colors.muted)).wrap());
}

pub fn input(ui: &mut egui::Ui, edit: egui::TextEdit<'_>) -> egui::Response {
	let colors = palette(ui);
	let response = ui.add(
		edit.desired_width(f32::INFINITY)
			.background_color(colors.base)
			.frame(
				egui::Frame::new()
					.fill(colors.base)
					.corner_radius(8)
					.inner_margin(egui::Margin::symmetric(12, 9)),
			),
	);
	let stroke = if response.has_focus() {
		Stroke::new(2.0, colors.accent)
	} else {
		Stroke::new(1.0, colors.border)
	};
	ui.painter()
		.rect_stroke(response.rect, 8, stroke, egui::StrokeKind::Inside);
	response
}

pub fn search_input(
	ui: &mut egui::Ui,
	text: &mut String,
	hint: &str,
	width: f32,
) -> egui::Response {
	let p = palette(ui);
	let (rect, _) = ui.allocate_exact_size(egui::vec2(width, SELECT_HEIGHT), egui::Sense::hover());
	ui.painter().rect_filled(rect, 8, p.base);
	let glyph = egui::Rect::from_center_size(
		rect.left_center() + egui::vec2(20.0, 0.0),
		egui::Vec2::splat(16.0),
	);
	crate::icons::paint(ui.painter(), crate::icons::Icon::Search, glyph, p.muted);
	let inside = egui::Rect::from_min_max(
		egui::pos2(rect.left() + 38.0, rect.top()),
		egui::pos2(rect.right() - 36.0, rect.bottom()),
	);
	let hint = crate::i18n::translate_if_key(hint);
	let mut field = ui.new_child(
		egui::UiBuilder::new()
			.id_salt(("search-input", &*hint))
			.max_rect(inside)
			.layout(egui::Layout::left_to_right(egui::Align::Center)),
	);
	let mut response = field.add(
		egui::TextEdit::singleline(text)
			.frame(egui::Frame::NONE)
			.hint_text(RichText::new(&*hint).color(p.muted))
			.char_limit(100)
			.align(egui::Align2::LEFT_CENTER)
			.desired_width(inside.width()),
	);
	if !text.is_empty() {
		let mut corner = ui.new_child(
			egui::UiBuilder::new()
				.id_salt(("search-clear", &*hint))
				.max_rect(egui::Rect::from_center_size(
					rect.right_center() - egui::vec2(18.0, 0.0),
					egui::Vec2::splat(24.0),
				)),
		);
		if crate::icons::button(
			&mut corner,
			crate::icons::Icon::Close,
			24.0,
			&crate::i18n::translate("friends-search-clear-search"),
		)
		.clicked()
		{
			text.clear();
			response.mark_changed();
			response.request_focus();
		}
	}
	let stroke = if response.has_focus() {
		Stroke::new(2.0, p.accent)
	} else {
		Stroke::new(1.0, p.border)
	};
	ui.painter()
		.rect_stroke(rect, 8, stroke, egui::StrokeKind::Inside);
	response
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
	Info,
	Success,
	Warning,
	Error,
}

pub fn notice(ui: &mut egui::Ui, level: Level, text: &str) {
	let text = crate::i18n::translate_if_key(text);
	let colors = palette(ui);
	let (tint, icon) = match level {
		Level::Info => (colors.accent, crate::icons::Icon::Help),
		Level::Success => (colors.positive, crate::icons::Icon::Check),
		Level::Warning => (colors.warning, crate::icons::Icon::ShieldWarning),
		Level::Error => (colors.danger, crate::icons::Icon::ShieldWarning),
	};
	egui::Frame::new()
		.fill(tint.gamma_multiply(0.13))
		.stroke(Stroke::new(1.0, tint.gamma_multiply(0.45)))
		.corner_radius(8)
		.inner_margin(egui::Margin::symmetric(12, 10))
		.show(ui, |ui| {
			ui.set_width(ui.available_width());
			ui.horizontal_top(|ui| {
				ui.spacing_mut().item_spacing.x = 8.0;
				let (rect, _) =
					ui.allocate_exact_size(egui::Vec2::splat(16.0), egui::Sense::hover());
				crate::icons::paint(ui.painter(), icon, rect, tint);
				ui.add(egui::Label::new(RichText::new(text).size(13.0).color(colors.text)).wrap());
			});
		});
}

pub fn divider(ui: &mut egui::Ui) {
	ui.add_space(24.0);
	ui.separator();
	ui.add_space(24.0);
}

pub fn page_title(ui: &mut egui::Ui, title: &str) {
	let title = crate::i18n::translate_if_key(title);
	let p = palette(ui);
	ui.add(egui::Label::new(semibold(ui, title, 20.0).color(p.text_strong)).wrap());
	ui.add_space(12.0);
}

pub fn page_header(
	ui: &mut egui::Ui,
	title: &str,
	subtitle: Option<&str>,
	actions: impl FnOnce(&mut egui::Ui),
) {
	let title = crate::i18n::translate_if_key(title);
	let subtitle = subtitle.map(crate::i18n::translate_if_key);
	let p = palette(ui);
	// Actions take only their natural width from the right; with none, the title and
	// subtitle get the whole row.
	ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
		ui.spacing_mut().item_spacing.x = 8.0;
		actions(ui);
		let width = ui.available_width();
		ui.allocate_ui_with_layout(
			egui::vec2(width, 0.0),
			egui::Layout::top_down(egui::Align::Min),
			|ui| {
				ui.set_width(width);
				ui.spacing_mut().item_spacing.y = 4.0;
				ui.add(egui::Label::new(semibold(ui, title, 20.0).color(p.text_strong)).wrap());
				if let Some(subtitle) = subtitle {
					ui.add(
						egui::Label::new(RichText::new(subtitle).size(14.0).color(p.muted)).wrap(),
					);
				}
			},
		);
	});
	ui.add_space(20.0);
}

pub fn grid_gaps(x: i8, y: i8) -> egui::Margin {
	egui::Margin {
		left: 0,
		right: x,
		top: 0,
		bottom: y,
	}
}

pub fn section(ui: &mut egui::Ui, title: &str, help: Option<&str>) {
	let title = crate::i18n::translate_if_key(title);
	let help = help.map(crate::i18n::translate_if_key);
	let p = palette(ui);
	ui.label(medium(ui, title, 16.0).color(p.text_strong));
	if let Some(help) = help {
		ui.add(egui::Label::new(RichText::new(help).size(13.0).color(p.muted)).wrap());
	}
	ui.add_space(6.0);
}

pub fn list_height(ui: &egui::Ui, reserved: f32) -> f32 {
	(ui.available_height() - reserved).max(160.0)
}

pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
	if crate::settings_page::active() {
		if liquid(ui) {
			return egui::Frame::new().fill(if ui.visuals().dark_mode { Color32::from_rgba_unmultiplied(13,16,42,158) } else { Color32::from_rgba_unmultiplied(228,237,254,158) })
				.stroke(Stroke::new(1.0, Color32::from_white_alpha(81)))
				.corner_radius(16).inner_margin(egui::Margin::symmetric(14,10))
				.show(ui, |ui| { ui.set_width(ui.available_width()); add(ui) }).inner;
		}
		return ui.scope(add).inner;
	}
	let p = palette(ui);
	egui::Frame::new()
		.fill(p.raised)
		.stroke(Stroke::new(1.0, p.border))
		.corner_radius(8)
		.inner_margin(egui::Margin::symmetric(16, 12))
		.show(ui, |ui| {
			ui.set_width(ui.available_width());
			add(ui)
		})
		.inner
}

pub fn interactive_card_frame(ui: &egui::Ui, response: &egui::Response) -> egui::Frame {
	let p = palette(ui);
	let hot = ui.is_enabled() && (response.hovered() || response.has_focus());
	egui::Frame::new()
		.fill(if hot { p.hover } else { p.raised })
		.stroke(Stroke::new(1.0, if hot { p.accent } else { p.border }))
		.corner_radius(8)
}

pub fn empty_state(ui: &mut egui::Ui, icon: crate::icons::Icon, title: &str, detail: &str) {
	let title = crate::i18n::translate_if_key(title);
	let detail = crate::i18n::translate_if_key(detail);
	let p = palette(ui);
	egui::Frame::new()
		.inner_margin(egui::Margin::symmetric(24, 40))
		.show(ui, |ui| {
			ui.set_width(ui.available_width());
			ui.vertical_centered(|ui| {
				ui.spacing_mut().item_spacing.y = 6.0;
				let (rect, _) =
					ui.allocate_exact_size(egui::Vec2::splat(56.0), egui::Sense::hover());
				ui.painter()
					.circle_filled(rect.center(), 28.0, p.muted.gamma_multiply(0.3));
				crate::icons::paint(ui.painter(), icon, rect.shrink(16.0), p.text);
				ui.add_space(8.0);
				ui.add(egui::Label::new(semibold(ui, title, 15.0).color(p.text_strong)).wrap());
				ui.add(egui::Label::new(RichText::new(detail).size(13.0).color(p.muted)).wrap());
			});
		});
}

pub fn save_bar(
	ui: &mut egui::Ui,
	saving: Option<&str>,
	can_save: bool,
	can_reset: bool,
) -> (bool, bool) {
	let saving = saving.map_or_else(
		|| crate::i18n::translate("design-save-bar-careful-you-have-unsaved-changes"),
		crate::i18n::translate,
	);
	let p = palette(ui);
	ui.horizontal(|ui| {
		ui.spacing_mut().item_spacing.x = 8.0;
		ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
			let save = ui
				.add_enabled_ui(can_save, |ui| {
					button(ui, "design-save-bar-save-changes", ButtonKind::Primary)
				})
				.inner
				.clicked();
			let reset = ui
				.add_enabled_ui(can_reset, |ui| {
					button(ui, "design-save-bar-reset", ButtonKind::Neutral)
				})
				.inner
				.clicked();
			ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
				ui.add(egui::Label::new(medium(ui, &saving, 14.0).color(p.text_strong)).truncate());
			});
			(save, reset)
		})
		.inner
	})
	.inner
}

pub fn segmented(ui: &mut egui::Ui, labels: &[&str], selected: usize) -> Option<usize> {
	if labels.is_empty() {
		return None;
	}
	let labels: Vec<_> = labels
		.iter()
		.map(|label| crate::i18n::translate_if_key(label))
		.collect();
	let p = palette(ui);
	let font = FontId::new(13.0, medium_family(ui.ctx()));
	let widths: Vec<f32> = labels
		.iter()
		.map(|label| {
			ui.painter()
				.layout_no_wrap(label.clone(), font.clone(), p.text)
				.size()
				.x
				+ 28.0
		})
		.collect();
	let height = 32.0;
	let total = widths.iter().sum::<f32>() + 8.0;
	// Wrap to extra rows when the group exceeds the available width.
	let available = total.min(ui.available_width());
	let mut positions: Vec<(f32, f32)> = Vec::with_capacity(widths.len());
	let mut x = 4.0;
	let mut y = 4.0;
	for width in &widths {
		if x + width > available - 4.0 && x > 4.0 {
			x = 4.0;
			y += height + 4.0;
		}
		positions.push((x, y));
		x += width;
	}
	let (rect, base) = ui.allocate_exact_size(
		egui::vec2(available, y + height + 4.0),
		egui::Sense::hover(),
	);
	// Interact before painting so the whole group can be drawn in one pass.
	let segments: Vec<(egui::Rect, egui::Response)> = widths
		.iter()
		.enumerate()
		.map(|(index, _)| {
			let (offset_x, offset_y) = positions[index];
			let segment = egui::Rect::from_min_size(
				egui::pos2(rect.left() + offset_x, rect.top() + offset_y),
				egui::vec2(widths[index], height),
			);
			let response = ui.interact(segment, base.id.with(index), egui::Sense::click());
			(segment, response)
		})
		.collect();
	let enabled = ui.is_enabled();
	let painter = ui.painter();
	painter.rect_filled(
		rect,
		10,
		p.base.gamma_multiply(if enabled { 1.0 } else { 0.5 }),
	);
	let mut clicked = None;
	for (index, (segment, response)) in segments.iter().enumerate() {
		let active = index == selected;
		let hot = enabled && (response.hovered() || response.has_focus());
		if active {
			painter.rect_filled(*segment, 8, p.selected);
		} else if hot {
			painter.rect_filled(*segment, 8, p.hover);
		}
		if response.has_focus() {
			painter.rect_stroke(
				segment.shrink(1.0),
				8,
				Stroke::new(1.0, p.accent),
				egui::StrokeKind::Inside,
			);
		}
		let color = if !enabled {
			p.muted.gamma_multiply(0.5)
		} else if active {
			p.text_strong
		} else if hot {
			p.text
		} else {
			p.muted
		};
		painter.text(
			segment.center(),
			egui::Align2::CENTER_CENTER,
			&labels[index],
			font.clone(),
			color,
		);
		let label = labels[index].to_owned();
		response.widget_info(|| {
			egui::WidgetInfo::selected(egui::Role::RadioButton, enabled, active, &label)
		});
		if response.clicked() && !active {
			clicked = Some(index);
		}
	}
	clicked
}

pub struct Select {
	id_salt: egui::IdSalt,
	text: egui::WidgetText,
	width: Option<f32>,
	height: f32,
	icon: Option<crate::icons::Icon>,
}

impl Select {
	pub fn from_id_salt(id_salt: impl egui::AsIdSalt) -> Self {
		Self {
			id_salt: egui::IdSalt::new(id_salt),
			text: egui::WidgetText::default(),
			width: None,
			height: 300.0,
			icon: None,
		}
	}
	pub fn selected_text(mut self, text: impl Into<egui::WidgetText>) -> Self {
		self.text = text.into();
		self
	}
	pub fn width(mut self, width: f32) -> Self {
		self.width = Some(width);
		self
	}
	pub fn height(mut self, height: f32) -> Self {
		self.height = height;
		self
	}
	pub fn truncate(self) -> Self {
		self
	}
	pub fn icon(mut self, icon: crate::icons::Icon) -> Self {
		self.icon = Some(icon);
		self
	}
	pub fn show_ui<R>(
		self,
		ui: &mut egui::Ui,
		add_contents: impl FnOnce(&mut egui::Ui) -> R,
	) -> egui::InnerResponse<Option<R>> {
		let p = palette(ui);
		let width = self
			.width
			.unwrap_or(ui.spacing().combo_width)
			.min(ui.available_width())
			.max(48.0);
		let id = ui.make_persistent_id(self.id_salt);
		let (rect, _) =
			ui.allocate_exact_size(egui::vec2(width, SELECT_HEIGHT), egui::Sense::hover());
		let response = ui.interact(rect, id, egui::Sense::click());
		let label = self.text.text().to_owned();
		response.widget_info(|| {
			egui::WidgetInfo::labeled(egui::Role::ComboBox, ui.is_enabled(), &label)
		});
		let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
		if ui.is_rect_visible(rect) {
			let stroke = if !ui.is_enabled() {
				Stroke::new(1.0, p.border.gamma_multiply(0.6))
			} else if open || response.has_focus() {
				Stroke::new(1.0, p.accent)
			} else if response.hovered() {
				Stroke::new(1.0, p.muted)
			} else {
				Stroke::new(1.0, p.border)
			};
			ui.painter()
				.rect(rect, 8, p.base, stroke, egui::StrokeKind::Inside);
			let ink = if ui.is_enabled() {
				p.text_strong
			} else {
				p.muted
			};
			let mut left = rect.left() + 14.0;
			if let Some(icon) = self.icon {
				crate::icons::paint(
					ui.painter(),
					icon,
					egui::Rect::from_center_size(
						egui::pos2(left + 10.0, rect.center().y),
						egui::Vec2::splat(20.0),
					),
					ink,
				);
				left += 30.0;
			}
			let chevron = egui::Rect::from_center_size(
				rect.right_center() - egui::vec2(20.0, 0.0),
				egui::Vec2::splat(16.0),
			);
			let galley = self.text.into_galley(
				ui,
				Some(egui::TextWrapMode::Truncate),
				(chevron.left() - 8.0 - left).max(0.0),
				egui::TextStyle::Body,
			);
			ui.painter().galley(
				egui::pos2(left, rect.center().y - galley.size().y / 2.0),
				galley,
				ink,
			);
			crate::icons::paint(
				ui.painter(),
				crate::icons::Icon::ChevronDown,
				chevron,
				if open { p.text_strong } else { p.muted },
			);
		}
		let inner = egui::Popup::menu(&response)
			.width(width)
			.gap(6.0)
			.frame(
				egui::Frame::popup(ui.style())
					.fill(p.base)
					.stroke(Stroke::new(1.0, p.border))
					.inner_margin(6)
					.corner_radius(8),
			)
			.show(|ui| {
				ui.set_min_width(width - 12.0);
				let visuals = ui.visuals_mut();
				visuals.selection.bg_fill = p.selected;
				visuals.selection.stroke = Stroke::new(1.0, p.text_strong);
				for (state, fill) in [
					(&mut visuals.widgets.inactive, Color32::TRANSPARENT),
					(&mut visuals.widgets.hovered, p.hover),
					(&mut visuals.widgets.active, p.selected),
				] {
					state.weak_bg_fill = fill;
					state.bg_stroke = Stroke::NONE;
					state.corner_radius = egui::CornerRadius::same(6);
					// Highlights stay inside their row instead of bleeding past its neighbours.
					state.expansion = 0.0;
				}
				visuals.widgets.inactive.fg_stroke.color = p.text;
				visuals.widgets.hovered.fg_stroke.color = p.text_strong;
				visuals.widgets.active.fg_stroke.color = p.text_strong;
				ui.spacing_mut().button_padding = egui::vec2(10.0, 8.0);
				ui.spacing_mut().item_spacing.y = 2.0;
				egui::ScrollArea::vertical()
					.max_height(self.height)
					.auto_shrink([false, true])
					.show(ui, |ui| {
						ui.with_layout(
							egui::Layout::top_down_justified(egui::Align::LEFT),
							add_contents,
						)
						.inner
					})
					.inner
			})
			.map(|inner| inner.inner);
		egui::InnerResponse::new(inner, response)
	}
}

pub fn selection_row(
	ui: &mut egui::Ui,
	selected: bool,
	title: &str,
	detail: &str,
	leading: impl FnOnce(&mut egui::Ui, egui::Rect),
) -> egui::Response {
	let p = palette(ui);
	let (rect, response) =
		ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.0), egui::Sense::click());
	response.widget_info(|| {
		egui::WidgetInfo::selected(
			egui::Role::CheckBox,
			ui.is_enabled(),
			selected,
			format!("{title}, {detail}"),
		)
	});
	if !ui.is_rect_visible(rect) {
		return response;
	}
	if selected || response.hovered() || response.has_focus() {
		ui.painter()
			.rect_filled(rect, 8, if selected { p.selected } else { p.hover });
	}
	if response.has_focus() {
		ui.painter().rect_stroke(
			rect.shrink(1.0),
			8,
			Stroke::new(1.0, p.accent),
			egui::StrokeKind::Inside,
		);
	}
	leading(
		ui,
		egui::Rect::from_center_size(
			egui::pos2(rect.left() + 26.0, rect.center().y),
			egui::Vec2::splat(32.0),
		),
	);
	let marker = egui::Rect::from_center_size(
		egui::pos2(rect.right() - 20.0, rect.center().y),
		egui::Vec2::splat(20.0),
	);
	ui.painter()
		.rect_filled(marker, 5, if selected { p.accent } else { p.base });
	ui.painter().rect_stroke(
		marker,
		5,
		Stroke::new(1.5, if selected { p.accent } else { p.muted }),
		egui::StrokeKind::Inside,
	);
	if selected {
		crate::icons::paint(
			ui.painter(),
			crate::icons::Icon::Check,
			marker.shrink(3.0),
			p.accent_text,
		);
	}
	let left = rect.left() + 52.0;
	let right = marker.left() - 12.0;
	let text_width = (right - left).max(40.0);
	let title_color = if ui.is_enabled() {
		p.text_strong
	} else {
		p.muted
	};
	let title = ui.painter().layout(
		title.to_owned(),
		FontId::new(15.0, semibold_family(ui.ctx())),
		title_color,
		text_width,
	);
	let detail = ui.painter().layout(
		detail.to_owned(),
		FontId::proportional(12.0),
		p.muted,
		text_width,
	);
	ui.painter()
		.galley(egui::pos2(left, rect.top() + 9.0), title, title_color);
	ui.painter()
		.galley(egui::pos2(left, rect.top() + 30.0), detail, p.muted);
	response
}

const NARROW_ROW: f32 = 440.0;

pub fn row<R>(
	ui: &mut egui::Ui,
	title: &str,
	detail: Option<&str>,
	control: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
	let title = crate::i18n::translate_if_key(title);
	let detail = detail.map(crate::i18n::translate_if_key);
	let p = palette(ui);
	let width = ui.available_width();
	// Too narrow for text and control side by side: a pair of buttons would overlap the text.
	if width < NARROW_ROW {
		return ui
			.vertical(|ui| {
				ui.spacing_mut().item_spacing.y = 8.0;
				ui.add(egui::Label::new(medium(ui, &title, 15.0).color(p.text_strong)).wrap());
				if let Some(detail) = detail {
					ui.add(
						egui::Label::new(RichText::new(detail).size(13.0).color(p.muted)).wrap(),
					);
				}
				ui.horizontal(|ui| {
					ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control)
						.inner
				})
				.inner
			})
			.inner;
	}
	let text_width = (width * 0.55).max(120.0);
	ui.horizontal(|ui| {
		ui.spacing_mut().item_spacing.x = 12.0;
		ui.allocate_ui_with_layout(
			egui::vec2(text_width, 0.0),
			egui::Layout::top_down(egui::Align::Min),
			|ui| {
				ui.spacing_mut().item_spacing.y = 2.0;
				ui.add(egui::Label::new(medium(ui, &title, 15.0).color(p.text_strong)).wrap());
				if let Some(detail) = detail {
					ui.add(
						egui::Label::new(RichText::new(detail).size(13.0).color(p.muted)).wrap(),
					);
				}
			},
		);
		ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control)
			.inner
	})
	.inner
}

pub fn text_action(ui: &mut egui::Ui, label: &str) -> egui::Response {
	let label = crate::i18n::translate_if_key(label);
	let p = palette(ui);
	let galley = ui.painter().layout_no_wrap(
		label.to_owned(),
		FontId::new(13.0, medium_family(ui.ctx())),
		p.muted,
	);
	let (rect, response) =
		ui.allocate_exact_size(galley.size() + egui::vec2(12.0, 12.0), egui::Sense::click());
	response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label));
	let enabled = ui.is_enabled();
	let hot = enabled && (response.hovered() || response.has_focus());
	let color = if !enabled {
		p.muted.gamma_multiply(0.5)
	} else if hot {
		p.text_strong
	} else {
		p.muted
	};
	let painter = ui.painter();
	if hot {
		painter.rect_filled(rect, 6, p.hover);
	}
	let pos = rect.center() - galley.size() * 0.5;
	painter.galley_with_override_text_color(pos, galley.clone(), color);
	if hot {
		painter.line_segment(
			[
				egui::pos2(pos.x, rect.bottom() - 5.0),
				egui::pos2(pos.x + galley.size().x, rect.bottom() - 5.0),
			],
			Stroke::new(1.0, color),
		);
	}
	response
}

pub fn checkbox_mark(ui: &egui::Ui, rect: egui::Rect, on: bool, partly: bool, hot: bool) {
	let colors = palette(ui);
	if on || partly {
		ui.painter().rect_filled(rect, 5, colors.accent);
	} else {
		ui.painter().rect_stroke(
			rect,
			5,
			Stroke::new(1.0, if hot { colors.text } else { colors.muted }),
			egui::StrokeKind::Inside,
		);
	}
	if on {
		crate::icons::paint(
			ui.painter(),
			crate::icons::Icon::Check,
			rect.shrink(3.0),
			colors.accent_text,
		);
	} else if partly {
		ui.painter().hline(
			rect.x_range().shrink(5.0),
			rect.center().y,
			Stroke::new(2.0, colors.accent_text),
		);
	}
}

pub fn check_label(ui: &mut egui::Ui, on: &mut bool, label: &str) -> egui::Response {
	const BOX: f32 = 20.0;
	let color = palette(ui).text;
	let galley = ui.painter().layout(
		label.to_owned(),
		egui::FontId::proportional(14.0),
		color,
		(ui.available_width() - BOX - 10.0).max(24.0),
	);
	let (rect, mut response) = ui.allocate_exact_size(
		egui::vec2(BOX + 10.0 + galley.size().x, galley.size().y.max(BOX)),
		egui::Sense::click(),
	);
	if response.clicked() {
		*on = !*on;
		response.mark_changed();
	}
	let mark = egui::Rect::from_center_size(
		egui::pos2(rect.left() + BOX * 0.5, rect.center().y),
		egui::Vec2::splat(BOX),
	);
	let hot = response.hovered() || response.has_focus();
	checkbox_mark(ui, mark, *on, false, hot);
	ui.painter().galley(
		egui::pos2(mark.right() + 10.0, rect.center().y - galley.size().y * 0.5),
		galley,
		color,
	);
	response.widget_info(|| {
		egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, label)
	});
	response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn radio_mark(ui: &egui::Ui, rect: egui::Rect, on: bool, hot: bool) {
	let colors = palette(ui);
	let radius = rect.width() / 2.0;
	if on {
		ui.painter()
			.circle_filled(rect.center(), radius, colors.accent);
		ui.painter()
			.circle_filled(rect.center(), radius * 0.42, colors.accent_text);
	} else {
		ui.painter().circle_stroke(
			rect.center(),
			radius - 0.5,
			Stroke::new(1.0, if hot { colors.text } else { colors.muted }),
		);
	}
}

pub fn radio_row(
	ui: &mut egui::Ui,
	selected: bool,
	label: &str,
	detail: Option<&str>,
) -> egui::Response {
	let label = crate::i18n::translate_if_key(label);
	let detail = detail.map(crate::i18n::translate_if_key);
	let p = palette(ui);
	let width = ui.available_width();
	let text_width = (width - 44.0).max(80.0);
	let title = ui.painter().layout(
		label.to_owned(),
		FontId::new(15.0, medium_family(ui.ctx())),
		p.text_strong,
		text_width,
	);
	let detail = detail.map(|text| {
		ui.painter().layout(
			text.to_owned(),
			FontId::proportional(13.0),
			p.muted,
			text_width,
		)
	});
	let text_height = title.size().y + detail.as_ref().map_or(0.0, |d| d.size().y + 2.0);
	let (rect, response) = ui.allocate_exact_size(
		egui::vec2(width, text_height.max(20.0) + 16.0),
		egui::Sense::click(),
	);
	response.widget_info(|| {
		egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), selected, &label)
	});
	let enabled = ui.is_enabled();
	let hot = enabled && (response.hovered() || response.has_focus());
	let painter = ui.painter();
	if hot {
		painter.rect_filled(rect.expand2(egui::vec2(8.0, 0.0)), 8, p.hover);
	}
	let marker = egui::pos2(rect.left() + 10.0, rect.top() + 8.0 + title.size().y * 0.5);
	let ring = if selected {
		p.accent
	} else if hot {
		p.text
	} else {
		p.muted
	};
	painter.circle_stroke(
		marker,
		9.0,
		Stroke::new(2.0, ring.gamma_multiply(if enabled { 1.0 } else { 0.4 })),
	);
	if selected {
		painter.circle_filled(
			marker,
			4.5,
			ring.gamma_multiply(if enabled { 1.0 } else { 0.4 }),
		);
	}
	let text_color = if enabled {
		p.text_strong
	} else {
		p.text_strong.gamma_multiply(0.5)
	};
	let mut y = rect.top() + 8.0;
	painter.galley(egui::pos2(rect.left() + 32.0, y), title.clone(), text_color);
	y += title.size().y + 2.0;
	if let Some(detail) = detail {
		painter.galley(egui::pos2(rect.left() + 32.0, y), detail, p.muted);
	}
	response
}

pub fn slider<T: egui::emath::Numeric>(
	ui: &mut egui::Ui,
	value: &mut T,
	range: std::ops::RangeInclusive<T>,
	suffix: &str,
) -> egui::Response {
	let p = palette(ui);
	let (min, max) = (range.start().to_f64(), range.end().to_f64());
	let span = (max - min).max(f64::EPSILON);
	let width = ui.available_width();
	let readout_width = 64.0;
	let (id, rect) = ui.allocate_space(egui::vec2(width, 28.0));
	let mut response = ui.interact(
		rect.with_max_x(rect.right() - readout_width),
		id,
		egui::Sense::click_and_drag(),
	);
	let track = egui::Rect::from_min_max(
		egui::pos2(rect.left() + 9.0, rect.center().y - 3.0),
		egui::pos2(rect.right() - readout_width - 9.0, rect.center().y + 3.0),
	);
	let enabled = ui.is_enabled();
	let mut current = value.to_f64();
	if enabled {
		if (response.dragged() || response.clicked() || response.drag_started())
			&& let Some(pointer) = response.interact_pointer_pos()
		{
			let t = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0) as f64;
			current = min + t * span;
		}
		if response.has_focus() {
			let step = if T::INTEGRAL { 1.0 } else { span / 100.0 };
			let mut delta = 0.0;
			ui.input(|input| {
				if input.key_pressed(egui::Key::ArrowLeft)
					|| input.key_pressed(egui::Key::ArrowDown)
				{
					delta -= step;
				}
				if input.key_pressed(egui::Key::ArrowRight) || input.key_pressed(egui::Key::ArrowUp)
				{
					delta += step;
				}
			});
			current += delta;
		}
	}
	if T::INTEGRAL {
		current = current.round();
	}
	current = current.clamp(min, max);
	if current != value.to_f64() {
		*value = T::from_f64(current);
		response.mark_changed();
	}
	let readout = if T::INTEGRAL {
		format!("{}{suffix}", current as i64)
	} else {
		format!("{current:.1}{suffix}")
	};
	response.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), current, readout.clone()));
	let t = ((current - min) / span) as f32;
	let knob = egui::pos2(track.left() + track.width() * t, track.center().y);
	let hot = enabled && (response.hovered() || response.dragged() || response.has_focus());
	let alpha = if enabled { 1.0 } else { 0.4 };
	let painter = ui.painter();
	// The bar lines up with the text above it; the knob stops where it would stick out.
	let bar = track.expand2(egui::vec2(9.0, 0.0));
	painter.rect_filled(bar, 3, p.border.gamma_multiply(alpha));
	painter.rect_filled(bar.with_max_x(knob.x), 3, p.accent.gamma_multiply(alpha));
	if hot {
		painter.circle_filled(knob, 13.0, p.accent.gamma_multiply(0.18));
	}
	painter.circle(
		knob,
		if response.dragged() { 9.0 } else { 8.0 },
		Color32::WHITE.gamma_multiply(alpha),
		Stroke::new(
			1.0,
			Color32::from_black_alpha(if enabled { 40 } else { 15 }),
		),
	);
	let pill = egui::Rect::from_center_size(
		egui::pos2(rect.right() - readout_width * 0.5, track.center().y),
		egui::vec2(readout_width, 20.0),
	);
	let fmt_suffix = suffix.to_string();
	let parse_suffix = fmt_suffix.clone();
	let editor = ui
		.scope_builder(
			egui::UiBuilder::new().max_rect(pill).layout(
				egui::Layout::top_down(egui::Align::Max)
					.with_main_justify(true)
					.with_cross_justify(true),
			),
			|ui| {
				ui.spacing_mut().interact_size.y = 20.0;
				ui.spacing_mut().button_padding.y = 0.0;
				ui.spacing_mut().button_padding.x = 4.0;
				ui.add(
					egui::DragValue::new(value)
						.clip_text(true)
						.range(range)
						.speed(if T::INTEGRAL { 1.0 } else { span / 100.0 })
						.fixed_decimals(if T::INTEGRAL { 0 } else { 1 })
						.custom_formatter(move |n, _| {
							if T::INTEGRAL {
								format!("{}{fmt_suffix}", n.round() as i64)
							} else {
								format!("{n:.1}{fmt_suffix}")
							}
						})
						.custom_parser(move |text| {
							let trimmed = text.trim().trim_end_matches(&parse_suffix).trim();
							trimmed.parse::<f64>().ok()
						})
						.update_while_editing(false),
				)
			},
		)
		.inner;
	if enabled && (response.hovered() || response.dragged()) {
		ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
	}
	response | editor
}

#[cfg(debug_assertions)]
#[cfg_attr(test, test)]
pub fn debug_slider_check() {
	let ctx = egui::Context::default();
	apply(&ctx);
	let mut value = 94u16;
	let mut frame = |events| {
		let mut rect = egui::Rect::NOTHING;
		let mut changed = false;
		ctx.run_ui(
			egui::RawInput {
				screen_rect: Some(egui::Rect::from_min_size(
					egui::Pos2::ZERO,
					egui::vec2(500.0, 100.0),
				)),
				events,
				..Default::default()
			},
			|ui| {
				let response = slider(ui, &mut value, 80..=150, "%");
				rect = response.rect;
				changed = response.changed();
			},
		)
		.drop_without_applying_deltas();
		(value, changed, rect)
	};
	frame(vec![]);
	let (_, _, rect) = frame(vec![]);
	let pointer = |pos, pressed| {
		vec![
			egui::Event::PointerMoved(pos),
			egui::Event::PointerButton {
				pos,
				button: egui::PointerButton::Primary,
				pressed,
				modifiers: egui::Modifiers::NONE,
			},
		]
	};
	let edit = rect.right_center() - egui::vec2(32.0, 0.0);
	for input in ["110", "999", "invalid"] {
		let before = frame(vec![]).0;
		frame(pointer(edit, true));
		assert_eq!(
			frame(pointer(edit, false)).0,
			before,
			"clicking the value must not move the track"
		);
		frame(vec![]);
		assert_eq!(
			frame(vec![egui::Event::Text(input.into())]).0,
			before,
			"typing must wait for commit"
		);
		let (value, changed, _) = frame(vec![egui::Event::Key {
			key: egui::Key::Enter,
			physical_key: None,
			pressed: true,
			repeat: false,
			modifiers: egui::Modifiers::NONE,
		}]);
		assert_eq!(
			value,
			match input {
				"110" => 110,
				"999" => 150,
				_ => before,
			}
		);
		assert_eq!(changed, value != before);
		frame(vec![]);
	}
	let left = rect.left_center() + egui::vec2(9.0, 0.0);
	frame(pointer(left, true));
	assert_eq!(frame(pointer(left, false)).0, 80, "track clicks still work");
	println!(
		"Settings slider debug check passed: click to edit, deferred commit, range bounds, invalid input, and track clicks."
	);
}

pub fn slider_row<T: egui::emath::Numeric>(
	ui: &mut egui::Ui,
	title: &str,
	detail: Option<&str>,
	value: &mut T,
	range: std::ops::RangeInclusive<T>,
	suffix: &str,
) -> egui::Response {
	let title = crate::i18n::translate_if_key(title);
	let detail = detail.map(crate::i18n::translate_if_key);
	let p = palette(ui);
	ui.vertical(|ui| {
		ui.spacing_mut().item_spacing.y = 4.0;
		ui.add(egui::Label::new(medium(ui, &title, 15.0).color(p.text_strong)).wrap());
		if let Some(detail) = detail {
			ui.add(egui::Label::new(RichText::new(detail).size(13.0).color(p.muted)).wrap());
		}
		slider(ui, value, range, suffix)
	})
	.inner
}

pub fn card_divider(ui: &mut egui::Ui) {
	if crate::settings_page::active() {
		ui.add_space(4.0);
		return;
	}
	let p = palette(ui);
	ui.add_space(6.0);
	let (rect, _) =
		ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
	ui.painter()
		.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, p.border));
	ui.add_space(6.0);
}

pub fn group<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
	let title = crate::i18n::translate_if_key(title);
	if crate::settings_page::active() {
		crate::settings_page::heading(ui, &title, |_| {});
	} else {
		let p = palette(ui);
		ui.add_space(4.0);
		ui.label(eyebrow(ui, title, p.muted));
	}
	card(ui, add)
}
pub fn group_with_reset(
	ui: &mut egui::Ui,
	title: &str,
	reset: &str,
	add: impl FnOnce(&mut egui::Ui),
) -> bool {
	let title = crate::i18n::translate_if_key(title);
	let clicked = if crate::settings_page::active() {
		crate::settings_page::heading(ui, &title, |ui| text_action(ui, reset).clicked())
	} else {
		let p = palette(ui);
		ui.add_space(4.0);
		ui.horizontal(|ui| {
			ui.label(eyebrow(ui, title, p.muted));
			ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
				text_action(ui, reset).clicked()
			})
			.inner
		})
		.inner
	};
	card(ui, add);
	clicked
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CodeColors {
	pub keyword: Color32,
	pub type_name: Color32,
	pub function: Color32,
	pub string: Color32,
	pub comment: Color32,
	pub number: Color32,
	pub constant: Color32,
	pub attribute: Color32,
	pub tag: Color32,
	pub punctuation: Color32,
	pub added: Color32,
	pub removed: Color32,
}
impl CodeColors {
	pub fn color(&self, token: crate::highlight::Token, plain: Color32) -> Color32 {
		use crate::highlight::Token;
		match token {
			Token::Plain => plain,
			Token::Keyword => self.keyword,
			Token::Type => self.type_name,
			Token::Function => self.function,
			Token::String => self.string,
			Token::Comment => self.comment,
			Token::Number => self.number,
			Token::Constant => self.constant,
			Token::Attribute => self.attribute,
			Token::Tag => self.tag,
			Token::Punctuation => self.punctuation,
			Token::Added => self.added,
			Token::Removed => self.removed,
		}
	}
}
pub fn code_colors(ui: &egui::Ui) -> CodeColors {
	let p = palette(ui);
	if ui.visuals().dark_mode {
		CodeColors {
			keyword: rgb(0xc792ea),
			type_name: rgb(0xffcb6b),
			function: rgb(0x82aaff),
			string: rgb(0xa5d97a),
			comment: p.muted,
			number: rgb(0xf78c6c),
			constant: rgb(0xf07178),
			attribute: rgb(0x89ddff),
			tag: rgb(0xf07178),
			punctuation: mix(p.text, p.muted, 0.5),
			added: p.positive,
			removed: p.danger,
		}
	} else {
		CodeColors {
			keyword: rgb(0x7c3aed),
			type_name: rgb(0xb45309),
			function: rgb(0x1d4ed8),
			string: rgb(0x15803d),
			comment: p.muted,
			number: rgb(0xc2410c),
			constant: rgb(0xbe185d),
			attribute: rgb(0x0e7490),
			tag: rgb(0xbe123c),
			punctuation: mix(p.text, p.muted, 0.5),
			added: p.positive,
			removed: p.danger,
		}
	}
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
	let lerp = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
	Color32::from_rgba_premultiplied(
		lerp(a.r(), b.r()),
		lerp(a.g(), b.g()),
		lerp(a.b(), b.b()),
		lerp(a.a(), b.a()),
	)
}

#[cfg(test)]
mod sign_in_widget_tests {
	use super::*;
	#[test]
	fn custom_themes_follow_the_resolved_system_appearance() {
		let mut theme = extensions::Theme::default();
		theme.light.colors.insert("chat".into(), "#fafaf0".into());
		theme.dark.colors.insert("chat".into(), "#101820".into());
		set_extension_theme(Some(&theme));
		let ctx = egui::Context::default();
		apply(&ctx);
		ctx.set_theme(egui::ThemePreference::System);
		for (detected, chat) in [
			(egui::Theme::Light, rgb(0xfafaf0)),
			(egui::Theme::Dark, rgb(0x101820)),
		] {
			// Wayland and X11 report no system theme; the desktop's detected preference lands here.
			ctx.options_mut(|options| options.fallback_theme = detected);
			ctx.run_ui(egui::RawInput::default(), |ui| {
				assert_eq!(ui.ctx().theme(), detected);
				assert_eq!(palette(ui).chat, chat);
			})
			.drop_without_applying_deltas();
		}
		set_extension_theme(None);
	}
}
