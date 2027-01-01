use crate::design;
use egui::emath::GuiRounding;
use egui::{Color32, ColorImage, Rect, Response, Sense, TextureHandle, Vec2};
use std::sync::OnceLock;

const ATLAS: &[u8] = include_bytes!("../../../assets/icons/atlas.png");
const INDEX: &str = include_str!("../../../assets/icons/index.tsv");
const COLUMNS: usize = 8;
const CELL: f32 = 64.0;
const GLYPH: f32 = 56.0;
const LAYER_CELLS: [u32; 4] = [16, 24, 32, 64];
const TEXTURE_KEY: &str = "phosphor-icons";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
	ChevronDown,
	ChevronRight,
	Gear,
	Microphone,
	MicrophoneSlash,
	Headphones,
	HeadphonesSlash,
	Pin,
	People,
	AddPeople,
	Profile,
	Search,
	Plus,
	Smile,
	Bell,
	Phone,
	InCall,
	HangUp,
	Video,
	VideoSlash,
	ScreenShare,
	StopScreenShare,
	Activities,
	Soundboard,
	Reply,
	Pencil,
	More,
	Inbox,
	Help,
	Reload,
	Threads,
	Speaker,
	Hash,
	Forum,
	Send,
	Attach,
	Close,
	External,
	GitHub,
	Twitch,
	Steam,
	Spotify,
	YouTube,
	XLogo,
	Reddit,
	Facebook,
	Instagram,
	TikTok,
	PayPal,
	Amazon,
	Bluesky,
	Mastodon,
	Skype,
	GameController,
	Television,
	Globe,
	Link,
	Copy,
	Verified,
	Calendar,
	XCord,
	File,
	FileImage,
	FilePdf,
	FileZip,
	FileText,
	FileCode,
	FileAudio,
	FileVideo,
	Trash,
	ArrowDown,
	ArrowUp,
	Check,
	Gif,
	Sticker,
	Star,
	StarFill,
	Fire,
	ArrowLeft,
	PlayStation,
	BattleNet,
	EpicGames,
	LeagueOfLegends,
	RiotGames,
	Bungie,
	Roblox,
	Crunchyroll,
	Ebay,
	Folder,
	FolderOpen,
	CaretLeft,
	Download,
	ArrowRight,
	Image,
	Sparkle,
	Compass,
	Megaphone,
	ShieldWarning,
	Crown,
	ChartBar,
	ShoppingCart,
	Lock,
	EyeSlash,
	Sliders,
	SortArrows,
	Thread,
	DeviceMobile,
	Servers,
	Fullscreen,
	Cut,
	Paste,
	SelectAll,
	Eye,
	Gavel,
	Shield,
	User,
	MoreVertical,
	Grip,
	Bookmark,
	Clock,
	Apps,
	MarkUnread,
	Flag,
	Info,
	Insights,
	CalendarPlus,
	FolderPlus,
	AddRound,
	Leave,
	LockOpen,
	Puzzle,
	Bubble,
	BellSlash,
	Hand,
	Stage,
	Boost,
	Sync,
	Envelope,
	Palette,
	Accessibility,
	Keyboard,
	Translate,
	Monitor,
	IdBadge,
	Forward,
}

impl Icon {
	pub const ALL: [Icon; 144] = [
		Icon::ChevronDown,
		Icon::ChevronRight,
		Icon::Gear,
		Icon::Microphone,
		Icon::MicrophoneSlash,
		Icon::Headphones,
		Icon::HeadphonesSlash,
		Icon::Pin,
		Icon::People,
		Icon::AddPeople,
		Icon::Profile,
		Icon::Search,
		Icon::Plus,
		Icon::Smile,
		Icon::Bell,
		Icon::Phone,
		Icon::InCall,
		Icon::HangUp,
		Icon::Video,
		Icon::VideoSlash,
		Icon::ScreenShare,
		Icon::StopScreenShare,
		Icon::Activities,
		Icon::Soundboard,
		Icon::Reply,
		Icon::Pencil,
		Icon::More,
		Icon::Inbox,
		Icon::Help,
		Icon::Reload,
		Icon::Threads,
		Icon::Speaker,
		Icon::Hash,
		Icon::Forum,
		Icon::Send,
		Icon::Attach,
		Icon::Close,
		Icon::External,
		Icon::GitHub,
		Icon::Twitch,
		Icon::Steam,
		Icon::Spotify,
		Icon::YouTube,
		Icon::XLogo,
		Icon::Reddit,
		Icon::Facebook,
		Icon::Instagram,
		Icon::TikTok,
		Icon::PayPal,
		Icon::Amazon,
		Icon::Bluesky,
		Icon::Mastodon,
		Icon::Skype,
		Icon::GameController,
		Icon::Television,
		Icon::Globe,
		Icon::Link,
		Icon::Copy,
		Icon::Verified,
		Icon::Calendar,
		Icon::XCord,
		Icon::File,
		Icon::FileImage,
		Icon::FilePdf,
		Icon::FileZip,
		Icon::FileText,
		Icon::FileCode,
		Icon::FileAudio,
		Icon::FileVideo,
		Icon::Trash,
		Icon::ArrowDown,
		Icon::ArrowUp,
		Icon::Check,
		Icon::Gif,
		Icon::Sticker,
		Icon::Star,
		Icon::StarFill,
		Icon::Fire,
		Icon::ArrowLeft,
		Icon::PlayStation,
		Icon::BattleNet,
		Icon::EpicGames,
		Icon::LeagueOfLegends,
		Icon::RiotGames,
		Icon::Bungie,
		Icon::Roblox,
		Icon::Crunchyroll,
		Icon::Ebay,
		Icon::Folder,
		Icon::FolderOpen,
		Icon::CaretLeft,
		Icon::Download,
		Icon::ArrowRight,
		Icon::Image,
		Icon::Sparkle,
		Icon::Compass,
		Icon::Megaphone,
		Icon::ShieldWarning,
		Icon::Crown,
		Icon::ChartBar,
		Icon::ShoppingCart,
		Icon::Lock,
		Icon::EyeSlash,
		Icon::Sliders,
		Icon::SortArrows,
		Icon::Thread,
		Icon::DeviceMobile,
		Icon::Servers,
		Icon::Fullscreen,
		Icon::Cut,
		Icon::Paste,
		Icon::SelectAll,
		Icon::Eye,
		Icon::Gavel,
		Icon::Shield,
		Icon::User,
		Icon::MoreVertical,
		Icon::Grip,
		Icon::Bookmark,
		Icon::Clock,
		Icon::Apps,
		Icon::MarkUnread,
		Icon::Flag,
		Icon::Info,
		Icon::Insights,
		Icon::CalendarPlus,
		Icon::FolderPlus,
		Icon::AddRound,
		Icon::Leave,
		Icon::LockOpen,
		Icon::Puzzle,
		Icon::Bubble,
		Icon::BellSlash,
		Icon::Hand,
		Icon::Stage,
		Icon::Boost,
		Icon::Sync,
		Icon::Envelope,
		Icon::Palette,
		Icon::Accessibility,
		Icon::Keyboard,
		Icon::Translate,
		Icon::Monitor,
		Icon::IdBadge,
	];
	fn asset(self) -> &'static str {
		match self {
			Icon::Folder => "folder",
			Icon::FolderOpen => "folder-open",
			Icon::ChevronDown => "caret-down",
			Icon::ChevronRight => "caret-right",
			Icon::Gear => "gear",
			Icon::Microphone => "microphone",
			Icon::MicrophoneSlash => "microphone-slash",
			Icon::Headphones => "headphones",
			Icon::HeadphonesSlash => "headphones-slash",
			Icon::Pin => "push-pin",
			Icon::People => "users",
			Icon::AddPeople => "user-plus",
			Icon::Profile => "user-circle",
			Icon::Search => "magnifying-glass",
			Icon::Plus => "plus",
			Icon::Smile => "smiley",
			Icon::Bell => "bell",
			Icon::Phone => "phone",
			Icon::InCall => "phone-call",
			Icon::HangUp => "phone-disconnect",
			Icon::Video => "video-camera",
			Icon::VideoSlash => "video-camera-slash",
			Icon::ScreenShare => "monitor-arrow-up",
			Icon::StopScreenShare => "monitor-x",
			Icon::Activities => "rocket-launch",
			Icon::Soundboard => "waveform",
			Icon::Reply | Icon::Forward => "arrow-bend-up-left",
			Icon::Pencil => "pencil-simple",
			Icon::More => "dots-three",
			Icon::Inbox => "tray",
			Icon::Help => "question",
			Icon::Reload => "arrow-clockwise",
			Icon::Threads => "chats",
			Icon::Thread => "thread",
			Icon::Speaker => "speaker-high",
			Icon::Hash => "hash",
			Icon::Forum => "chat-centered-text",
			Icon::Send => "paper-plane-right",
			Icon::Attach => "plus-circle",
			Icon::Close => "x",
			Icon::External => "arrow-square-out",
			Icon::GitHub => "github-logo",
			Icon::Twitch => "twitch-logo",
			Icon::Steam => "steam-logo",
			Icon::Spotify => "spotify-logo",
			Icon::YouTube => "youtube-logo",
			Icon::XLogo => "x-logo",
			Icon::Reddit => "reddit-logo",
			Icon::Facebook => "facebook-logo",
			Icon::Instagram => "instagram-logo",
			Icon::TikTok => "tiktok-logo",
			Icon::PayPal => "paypal-logo",
			Icon::Amazon => "amazon-logo",
			Icon::Bluesky => "bluesky",
			Icon::Mastodon => "mastodon-logo",
			Icon::Skype => "skype-logo",
			Icon::GameController => "game-controller",
			Icon::Television => "television",
			Icon::Globe => "globe",
			Icon::Link => "link",
			Icon::Copy => "copy",
			Icon::Verified => "seal-check",
			Icon::Calendar => "calendar-blank",
			Icon::XCord => "xcord-mark",
			Icon::File => "file",
			Icon::FileImage => "file-image",
			Icon::FilePdf => "file-pdf",
			Icon::FileZip => "file-zip",
			Icon::FileText => "file-text",
			Icon::FileCode => "file-code",
			Icon::FileAudio => "file-audio",
			Icon::FileVideo => "file-video",
			Icon::Trash => "trash",
			Icon::ArrowDown => "arrow-down",
			Icon::ArrowUp => "arrow-up",
			Icon::Check => "check",
			Icon::Gif => "gif",
			Icon::Sticker => "sticker",
			Icon::Star => "star",
			Icon::StarFill => "star-fill",
			Icon::Fire => "fire",
			Icon::ArrowLeft => "arrow-left",
			Icon::PlayStation => "playstation",
			Icon::BattleNet => "battle-net",
			Icon::EpicGames => "epic-games",
			Icon::LeagueOfLegends => "league-of-legends",
			Icon::RiotGames => "riot-games",
			Icon::Bungie => "bungie",
			Icon::Roblox => "roblox",
			Icon::Crunchyroll => "crunchyroll",
			Icon::Ebay => "ebay",
			Icon::CaretLeft => "caret-left",
			Icon::Download => "download-simple",
			Icon::ArrowRight => "arrow-right",
			Icon::Image => "image",
			Icon::Sparkle => "sparkle",
			Icon::Compass => "compass",
			Icon::Megaphone => "megaphone-simple",
			Icon::ShieldWarning => "shield-warning",
			Icon::Crown => "crown",
			Icon::ChartBar => "chart-bar",
			Icon::ShoppingCart => "shopping-cart-simple",
			Icon::Lock => "lock-simple",
			Icon::EyeSlash => "eye-slash",
			Icon::Sliders => "sliders-horizontal",
			Icon::SortArrows => "arrows-down-up",
			Icon::DeviceMobile => "device-mobile",
			Icon::Servers => "hard-drives",
			Icon::Fullscreen => "corners-out",
			Icon::Cut => "scissors",
			Icon::Paste => "clipboard-text",
			Icon::SelectAll => "selection-all",
			Icon::Eye => "eye",
			Icon::Gavel => "gavel",
			Icon::Shield => "shield",
			Icon::User => "user",
			Icon::MoreVertical => "dots-three-vertical",
			Icon::Grip => "dots-six-vertical",
			Icon::Bookmark => "bookmark-simple",
			Icon::Clock => "clock",
			Icon::Apps => "shapes",
			Icon::MarkUnread => "chat-teardrop-dots",
			Icon::Flag => "flag",
			Icon::Info => "info",
			Icon::Insights => "chart-line-up",
			Icon::CalendarPlus => "calendar-plus",
			Icon::FolderPlus => "folder-plus",
			Icon::AddRound => "plus-circle-outline",
			Icon::Leave => "sign-out",
			Icon::LockOpen => "lock-open",
			Icon::Puzzle => "puzzle-piece",
			Icon::Bubble => "chat-teardrop",
			Icon::BellSlash => "bell-slash",
			Icon::Hand => "hand-palm",
			Icon::Envelope => "envelope",
			Icon::Palette => "palette",
			Icon::Accessibility => "person-simple-circle",
			Icon::Keyboard => "keyboard",
			Icon::Translate => "translate",
			Icon::Monitor => "monitor",
			Icon::Stage => "microphone-stage",
			Icon::Boost => "hexagon",
			Icon::Sync => "arrows-clockwise",
			Icon::IdBadge => "id-badge",
		}
	}
	fn cell(self) -> usize {
		if self == Self::Forward {
			return Self::Reply.cell();
		}
		// Resolved once from the bundled index, then a plain array lookup per paint.
		static CELLS: OnceLock<[usize; Icon::ALL.len()]> = OnceLock::new();
		CELLS.get_or_init(|| {
			let mut cells = [0; Icon::ALL.len()];
			for icon in Icon::ALL {
				let asset = icon.asset();
				cells[icon as usize] = INDEX
					.lines()
					.find_map(|line| {
						let (name, cell) = line.split_once('\t').expect("bundled icon index");
						(name == asset).then(|| cell.parse().expect("bundled icon cell"))
					})
					.expect("every icon is in the bundled atlas");
			}
			cells
		})[self as usize]
	}
}

fn decoded() -> egui::ColorImage {
	let image = image::load_from_memory_with_format(ATLAS, image::ImageFormat::Png)
		.expect("bundled icon atlas")
		.into_rgba8();
	let size = [image.width() as usize, image.height() as usize];
	egui::ColorImage::from_rgba_unmultiplied(size, &image)
}

pub fn install(ctx: &egui::Context) {
	let _ = layer(ctx, 64);
	let _ = layer(ctx, 32);
}

#[derive(Clone, Default)]
struct AtlasLayers {
	cells: Vec<(u32, TextureHandle)>,
}

fn source_image() -> &'static ColorImage {
	static SOURCE: OnceLock<ColorImage> = OnceLock::new();
	SOURCE.get_or_init(decoded)
}

fn layer(ctx: &egui::Context, cell: u32) -> TextureHandle {
	let id = egui::Id::unique(TEXTURE_KEY);
	if let Some(layers) = ctx.data(|data| data.get_temp::<AtlasLayers>(id))
		&& let Some((_, texture)) = layers.cells.iter().find(|(stored, _)| *stored == cell)
	{
		return texture.clone();
	}
	let source = source_image();
	let longest = source.resolution()[0].max(source.resolution()[1]) as u32;
	let edge = (longest / CELL as u32) * cell;
	let image = crate::resample::downscale(source, edge.max(1));
	let texture = ctx.load_texture("Phosphor Icons 2.1.1", image, egui::TextureOptions::LINEAR);
	ctx.data_mut(|data| {
		let mut layers = data.get_temp::<AtlasLayers>(id).unwrap_or_default();
		if !layers.cells.iter().any(|(stored, _)| *stored == cell) {
			layers.cells.push((cell, texture.clone()));
		}
		data.insert_temp(id, layers);
	});
	texture
}

// Only the offline demo can load comparison artwork. The installed client uses
// its embedded icons and never reads preview files.
#[cfg(feature = "demo")]
fn preview_svg(icon: Icon) -> Option<&'static str> {
	static PACK: OnceLock<std::collections::HashMap<String,String>> = OnceLock::new();
	let icons = PACK.get_or_init(|| {
		let mut map = std::collections::HashMap::new();
		let Some(pack) = std::env::args().find_map(|s| s.strip_prefix("--icons=").map(str::to_owned))
			.filter(|s| matches!(s.as_str(),"A"|"B"|"C"|"D"|"E"|"F")) else { return map; };
		let root = std::path::Path::new("dist/gallery").join(pack);
		for icon in Icon::ALL {
			let name = format!("{icon:?}");
			if let Ok(svg) = std::fs::read_to_string(root.join(format!("{name}.svg"))) {
				map.insert(name,svg);
			}
		}
		map
	});
	if icons.is_empty() { return None; }
	icons.get(&format!("{icon:?}")).map(String::as_str)
}

fn bootstrap(icon: Icon) -> Option<&'static str> {
	Some(match icon {
		Icon::ChevronDown => include_str!("../../../assets/bootstrap/chevron-down.svg"),
		Icon::ChevronRight => include_str!("../../../assets/bootstrap/chevron-right.svg"),
		Icon::Gear => include_str!("../../../assets/bootstrap/gear-fill.svg"),
		Icon::Microphone => include_str!("../../../assets/bootstrap/mic-fill.svg"),
		Icon::MicrophoneSlash => include_str!("../../../assets/bootstrap/mic-mute-fill.svg"),
		Icon::Headphones => include_str!("../../../assets/bootstrap/headphones.svg"),
		Icon::HeadphonesSlash => include_str!("../../../assets/bootstrap/volume-mute-fill.svg"),
		Icon::Pin => include_str!("../../../assets/bootstrap/pin-angle-fill.svg"),
		Icon::People => include_str!("../../../assets/bootstrap/people-fill.svg"),
		Icon::AddPeople => include_str!("../../../assets/bootstrap/person-plus-fill.svg"),
		Icon::Profile => include_str!("../../../assets/bootstrap/person-circle.svg"),
		Icon::Search => include_str!("../../../assets/bootstrap/search.svg"),
		Icon::Plus => include_str!("../../../assets/bootstrap/plus.svg"),
		Icon::Smile => include_str!("../../../assets/bootstrap/emoji-smile-fill.svg"),
		Icon::Bell => include_str!("../../../assets/bootstrap/bell-fill.svg"),
		Icon::Phone => include_str!("../../../assets/bootstrap/telephone-fill.svg"),
		Icon::InCall => include_str!("../../../assets/bootstrap/telephone-outbound-fill.svg"),
		Icon::HangUp => include_str!("../../../assets/bootstrap/telephone-x-fill.svg"),
		Icon::Video => include_str!("../../../assets/bootstrap/camera-video-fill.svg"),
		Icon::VideoSlash => include_str!("../../../assets/bootstrap/camera-video-off-fill.svg"),
		Icon::ScreenShare => include_str!("../../../assets/bootstrap/display-fill.svg"),
		Icon::StopScreenShare => include_str!("../../../assets/bootstrap/x-square-fill.svg"),
		Icon::Activities => include_str!("../../../assets/bootstrap/controller.svg"),
		Icon::Soundboard => include_str!("../../../assets/bootstrap/soundwave.svg"),
		Icon::Reply => include_str!("../../../assets/bootstrap/reply-fill.svg"),
		Icon::Pencil => include_str!("../../../assets/bootstrap/pencil-fill.svg"),
		Icon::More => include_str!("../../../assets/bootstrap/three-dots.svg"),
		Icon::Inbox => include_str!("../../../assets/bootstrap/inbox-fill.svg"),
		Icon::Help => include_str!("../../../assets/bootstrap/question-circle-fill.svg"),
		Icon::Reload => include_str!("../../../assets/bootstrap/arrow-clockwise.svg"),
		Icon::Threads => include_str!("../../../assets/bootstrap/chat-square-text-fill.svg"),
		Icon::Speaker => include_str!("../../../assets/bootstrap/volume-up-fill.svg"),
		Icon::Hash => include_str!("../../../assets/bootstrap/hash.svg"),
		Icon::Forum => include_str!("../../../assets/bootstrap/chat-left-text-fill.svg"),
		Icon::Send => include_str!("../../../assets/bootstrap/send-fill.svg"),
		Icon::Attach => include_str!("../../../assets/bootstrap/plus-circle-fill.svg"),
		Icon::Close => include_str!("../../../assets/bootstrap/x.svg"),
		Icon::External => include_str!("../../../assets/bootstrap/box-arrow-up-right.svg"),
		Icon::GameController => include_str!("../../../assets/bootstrap/controller.svg"),
		Icon::Television => include_str!("../../../assets/bootstrap/tv-fill.svg"),
		Icon::Globe => include_str!("../../../assets/bootstrap/globe.svg"),
		Icon::Link => include_str!("../../../assets/bootstrap/link-45deg.svg"),
		Icon::Copy => include_str!("../../../assets/bootstrap/copy.svg"),
		Icon::Verified => include_str!("../../../assets/bootstrap/patch-check-fill.svg"),
		Icon::Calendar => include_str!("../../../assets/bootstrap/calendar-event-fill.svg"),
		Icon::File => include_str!("../../../assets/bootstrap/file-earmark-fill.svg"),
		Icon::FileImage => include_str!("../../../assets/bootstrap/file-earmark-image-fill.svg"),
		Icon::FilePdf => include_str!("../../../assets/bootstrap/file-earmark-pdf-fill.svg"),
		Icon::FileZip => include_str!("../../../assets/bootstrap/file-earmark-zip-fill.svg"),
		Icon::FileText => include_str!("../../../assets/bootstrap/file-earmark-text-fill.svg"),
		Icon::FileCode => include_str!("../../../assets/bootstrap/file-earmark-code-fill.svg"),
		Icon::FileAudio => include_str!("../../../assets/bootstrap/file-earmark-music-fill.svg"),
		Icon::FileVideo => include_str!("../../../assets/bootstrap/file-earmark-play-fill.svg"),
		Icon::Trash => include_str!("../../../assets/bootstrap/trash3-fill.svg"),
		Icon::ArrowDown => include_str!("../../../assets/bootstrap/arrow-down.svg"),
		Icon::ArrowUp => include_str!("../../../assets/bootstrap/arrow-up.svg"),
		Icon::Check => include_str!("../../../assets/bootstrap/check-lg.svg"),
		Icon::Sticker => include_str!("../../../assets/bootstrap/sticky-fill.svg"),
		Icon::Star => include_str!("../../../assets/bootstrap/star.svg"),
		Icon::StarFill => include_str!("../../../assets/bootstrap/star-fill.svg"),
		Icon::Fire => include_str!("../../../assets/bootstrap/fire.svg"),
		Icon::ArrowLeft => include_str!("../../../assets/bootstrap/arrow-left.svg"),
		Icon::Folder => include_str!("../../../assets/bootstrap/folder-fill.svg"),
		Icon::FolderOpen => include_str!("../../../assets/bootstrap/folder2-open.svg"),
		Icon::CaretLeft => include_str!("../../../assets/bootstrap/caret-left-fill.svg"),
		Icon::Download => include_str!("../../../assets/bootstrap/download.svg"),
		Icon::ArrowRight => include_str!("../../../assets/bootstrap/arrow-right.svg"),
		Icon::Image => include_str!("../../../assets/bootstrap/image-fill.svg"),
		Icon::Sparkle => include_str!("../../../assets/bootstrap/stars.svg"),
		Icon::Compass => include_str!("../../../assets/bootstrap/compass-fill.svg"),
		Icon::Megaphone => include_str!("../../../assets/bootstrap/megaphone-fill.svg"),
		Icon::ShieldWarning => include_str!("../../../assets/bootstrap/shield-fill-exclamation.svg"),
		Icon::ChartBar => include_str!("../../../assets/bootstrap/bar-chart-fill.svg"),
		Icon::ShoppingCart => include_str!("../../../assets/bootstrap/cart-fill.svg"),
		Icon::Lock => include_str!("../../../assets/bootstrap/lock-fill.svg"),
		Icon::EyeSlash => include_str!("../../../assets/bootstrap/eye-slash-fill.svg"),
		Icon::Sliders => include_str!("../../../assets/bootstrap/sliders.svg"),
		Icon::SortArrows => include_str!("../../../assets/bootstrap/arrow-down-up.svg"),
		Icon::Thread => include_str!("../../../assets/bootstrap/chat-text-fill.svg"),
		Icon::DeviceMobile => include_str!("../../../assets/bootstrap/phone-fill.svg"),
		Icon::Servers => include_str!("../../../assets/bootstrap/hdd-stack-fill.svg"),
		Icon::Fullscreen => include_str!("../../../assets/bootstrap/fullscreen.svg"),
		Icon::Cut => include_str!("../../../assets/bootstrap/scissors.svg"),
		Icon::Paste => include_str!("../../../assets/bootstrap/clipboard-fill.svg"),
		Icon::SelectAll => include_str!("../../../assets/bootstrap/bounding-box.svg"),
		Icon::Eye => include_str!("../../../assets/bootstrap/eye-fill.svg"),
		Icon::Shield => include_str!("../../../assets/bootstrap/shield-fill.svg"),
		Icon::User => include_str!("../../../assets/bootstrap/person-fill.svg"),
		Icon::MoreVertical => include_str!("../../../assets/bootstrap/three-dots-vertical.svg"),
		Icon::Grip => include_str!("../../../assets/bootstrap/grip-vertical.svg"),
		Icon::Bookmark => include_str!("../../../assets/bootstrap/bookmark-fill.svg"),
		Icon::Clock => include_str!("../../../assets/bootstrap/clock-fill.svg"),
		Icon::Apps => include_str!("../../../assets/bootstrap/grid-fill.svg"),
		Icon::MarkUnread => include_str!("../../../assets/bootstrap/envelope-exclamation-fill.svg"),
		Icon::Flag => include_str!("../../../assets/bootstrap/flag-fill.svg"),
		Icon::Info => include_str!("../../../assets/bootstrap/info-circle-fill.svg"),
		Icon::Insights => include_str!("../../../assets/bootstrap/graph-up.svg"),
		Icon::CalendarPlus => include_str!("../../../assets/bootstrap/calendar-plus-fill.svg"),
		Icon::FolderPlus => include_str!("../../../assets/bootstrap/folder-plus.svg"),
		Icon::AddRound => include_str!("../../../assets/bootstrap/plus-circle-fill.svg"),
		Icon::Leave => include_str!("../../../assets/bootstrap/box-arrow-right.svg"),
		Icon::LockOpen => include_str!("../../../assets/bootstrap/unlock-fill.svg"),
		Icon::Puzzle => include_str!("../../../assets/bootstrap/puzzle-fill.svg"),
		Icon::Bubble => include_str!("../../../assets/bootstrap/chat-fill.svg"),
		Icon::BellSlash => include_str!("../../../assets/bootstrap/bell-slash-fill.svg"),
		Icon::Hand => include_str!("../../../assets/bootstrap/hand-index-thumb-fill.svg"),
		Icon::Stage => include_str!("../../../assets/bootstrap/broadcast.svg"),
		Icon::Boost => include_str!("../../../assets/bootstrap/lightning-charge-fill.svg"),
		Icon::Sync => include_str!("../../../assets/bootstrap/arrow-repeat.svg"),
		Icon::Envelope => include_str!("../../../assets/bootstrap/envelope-fill.svg"),
		Icon::Palette => include_str!("../../../assets/bootstrap/palette-fill.svg"),
		Icon::Accessibility => include_str!("../../../assets/bootstrap/universal-access.svg"),
		Icon::Keyboard => include_str!("../../../assets/bootstrap/keyboard-fill.svg"),
		Icon::Translate => include_str!("../../../assets/bootstrap/translate.svg"),
		Icon::Monitor => include_str!("../../../assets/bootstrap/display-fill.svg"),
		Icon::IdBadge => include_str!("../../../assets/bootstrap/person-badge-fill.svg"),
		Icon::Forward => include_str!("../../../assets/bootstrap/forward-fill.svg"),
		_ => return None,
	})
}

// X-Cord's own two-tone outlines. Alpha is preserved by the monochrome
// atlas so the same paths follow the text or accent colour of any theme.
const XCORD_PACK:u8=3;
fn xcord_asset(icon:Icon)->Option<&'static str>{
    macro_rules! glyph {
        ($markup:literal) => {concat!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,$markup,"</svg>")};
    }
    use Icon::*;
    Some(match icon{
        Microphone=>glyph!("<rect x='8' y='2' width='8' height='12.5' rx='4' fill='white' fill-opacity='.27'/><path d='M13.5 6H16m-2.5 3H16M4.6 10.8a7.4 7.4 0 0 0 14.8 0M12 18.2V22M9 22h6'/>"),
        MicrophoneSlash=>glyph!("<path d='M8.4 4.5a4 4 0 0 1 7.6 1.8v4.3M8 9v1.7a4 4 0 0 0 5.3 3.8M4.6 10.8a7.4 7.4 0 0 0 11.6 6.1m2.5-3.1a7 7 0 0 0 .7-3M12 18.2V22m-3 0h6M3 3l18 18'/>"),
        Headphones=>glyph!("<path d='M2.6 15v-3a9.4 9.4 0 0 1 18.8 0v3M7 5.4Q12 2.7 17 5.4'/><path fill='white' fill-opacity='.34' d='M8 13q0-2-2-1.6l-1.1.3q-2.4.6-2.4 3v2.2q0 2.5 2.6 3.4l1 .3Q8 21.3 8 19zm8 0q0-2 2-1.6l1.1.3q2.4.6 2.4 3v2.2q0 2.5-2.6 3.4l-1 .3Q16 21.3 16 19z'/>"),
        HeadphonesSlash=>glyph!("<path d='M2.5 15v-3Q2.5 8.5 5 6m3.3-2.6A9.5 9.5 0 0 1 21.5 12v4M8 13q0-2-2-1.6l-1.1.3q-2.4.6-2.4 3v2.2q0 2.5 2.6 3.4l1 .3Q8 21.3 8 19zM18 11.6l1.3.2q2.2.4 2.2 3M16 16v3q0 2 2 1.6l1-.3M3 3l18 18'/>"),
        Video=>glyph!("<rect x='2' y='5' width='13.8' height='14' rx='4' fill='white' fill-opacity='.23'/><path d='m16 10 4.6-2.9q1.4-.8 1.4.9v8q0 1.7-1.4.9L16 14Z' fill='white' fill-opacity='.55'/><path d='M5.5 8.7h2.8'/>"),
        VideoSlash=>glyph!("<path d='M9.5 5H12q4 0 4 4v2.5M4.7 5.3Q2 6 2 9v6q0 4 4 4h6q3 0 3.7-2.6M16 10l4.6-2.9q1.4-.8 1.4.9v8q0 1.7-1.4.9L19 16M3 3l18 18'/>"),
        ScreenShare=>glyph!("<rect x='2' y='3.7' width='20' height='14' rx='3.8' fill='white' fill-opacity='.2'/><path d='M8 21h8M12 17.7V21M8.7 10.8 12 7.5l3.3 3.3M12 8.5v5.6'/>"),
        StopScreenShare=>glyph!("<rect x='2' y='3.7' width='20' height='14' rx='3.8' fill='white' fill-opacity='.24'/><path d='M8 21h8M12 17.7V21M9.5 8.1l5 5m0-5-5 5'/>"),
        Monitor|Television=>glyph!("<rect x='2' y='3.7' width='20' height='14' rx='3.8' fill='white' fill-opacity='.2'/><path d='M8 21h8M12 17.7V21M6 7.5h4'/>"),
        Soundboard=>glyph!("<path d='M2.5 10v4M7.2 5v13m9.6-11v13m4.7-10v4' stroke-width='2.65'/><rect x='10.6' y='2' width='2.8' height='20' rx='1.4' stroke='none' fill='white'/><path d='M16.8 3.2v.2' stroke-width='2.65'/>"),
        Speaker=>glyph!("<path d='M3.7 8.5H6l4.2-3.4Q12 3.6 12 6v12q0 2.4-1.8.9L6 15.5H3.7Q2 15.5 2 13.8v-3.6q0-1.7 1.7-1.7Z' fill='white' fill-opacity='.3'/><path d='M15.9 8.5a5 5 0 0 1 0 7m3-10a9 9 0 0 1 0 13'/>"),
        Phone=>glyph!("<path fill='white' fill-opacity='.26' d='M7.7 3q-1-1.6-2.5-.5L3.4 4q-1.9 1.8-.5 5.2Q6.6 18 15.6 21.3q2.9 1 4.6-.9l1.3-1.9q1.1-1.6-.7-2.6l-4.1-2q-1.2-.6-2.1.5l-1.4 1.7a15.6 15.6 0 0 1-5.6-5.5L9.3 9q1-.9.4-2Z'/>"),
        InCall=>glyph!("<path fill='white' fill-opacity='.25' d='m7.6 3.8 2 3.6q.7 1.1-.4 2.1L8 10.6q2.1 3.5 5.4 5.4l1.3-1.4q.8-.8 2-.3l3.6 2q2 1 .5 2.9-2.3 3.1-5.6 1.8C9.5 19 5.1 14.4 3 8.9 1.9 6.1 3 4.5 5 3q1.6-1.1 2.6.8Z'/><path d='M14 3a8 8 0 0 1 7 7m-7-3.3a4.2 4.2 0 0 1 3.3 3.3'/>"),
        HangUp=>glyph!("<path fill='white' fill-opacity='.37' d='M2 14q0-3.2 2.7-4.5Q12 6 19.3 9.5 22 10.8 22 14v1.4q0 1.6-1.8 1.3l-3.8-.9q-1.5-.3-1.5-1.7v-1.6a11.2 11.2 0 0 0-5.8 0v1.6q0 1.4-1.5 1.7l-3.8.9Q2 17 2 15.4Z'/>"),
        Send=>glyph!("<path d='M3.3 9.7 20 2.6q2-.9 1.5 1.4l-4.7 16q-.8 2.6-2.2.4L10 14 3 12q-2.6-.9.3-2.3Z' fill='white' fill-opacity='.28'/><path d='m10 14 5.7-5.1'/>"),
        Attach=>glyph!("<path d='m8.6 12 7.1-7.1a3.9 3.9 0 0 1 5.5 5.5l-9.4 9.4a5.8 5.8 0 0 1-8.2-8.2l9.1-9.1M16.8 9l-7.6 7.6a1.8 1.8 0 0 1-2.6-2.5l2-2.1'/>"),
        Plus=>glyph!("<path d='M4 12h16M12 4v16' stroke-width='2.65'/>"),
        AddRound=>glyph!("<circle cx='12' cy='12' r='9.5' fill='white' fill-opacity='.22'/><path d='M8 12h8M12 8v8'/>"),
        Gear=>glyph!("<path fill='white' fill-opacity='.22' d='M10 2h4l.9 2.6 2.1 1.2 2.6-.5 2 3.4-1.8 2V13l1.8 2.2-2 3.5-2.6-.5-2.1 1.2L14 22h-4l-.9-2.6L7 18.2l-2.6.5-2-3.5L4.2 13v-2.3l-1.8-2 2-3.4 2.6.5 2.1-1.2Z'/><circle cx='12' cy='12' r='3.7'/>"),
        Pin=>glyph!("<path fill='white' fill-opacity='.24' d='m14.1 2.4 7.5 7.5-2.7.5-4 3.9-.5 4.2-8.9-8.9 4.2-.5 3.9-4Z'/><path d='M9.7 14.3 3 21'/>"),
        Search=>glyph!("<circle cx='10.4' cy='10.4' r='7.6' fill='white' fill-opacity='.16'/><path d='M16 16l5.5 5.5' stroke-width='2.7'/><path d='M6.7 10.6q0-3.3 3.5-3.8' stroke-opacity='.76'/>"),
        People=>glyph!("<circle cx='9.4' cy='7.8' r='4.4' fill='white' fill-opacity='.25'/><path d='M2 20.3c0-7.8 14.8-7.8 14.8 0Z' fill='white' fill-opacity='.23'/><path d='M16.3 4.5a3.7 3.7 0 0 1 0 7.1M18.5 15q3.5 1.1 3.5 4.8'/>"),
        AddPeople=>glyph!("<circle cx='8.5' cy='7.7' r='4.3' fill='white' fill-opacity='.24'/><path d='M1.8 20c0-7.3 13.4-7.3 13.4 0Z' fill='white' fill-opacity='.25'/><path d='M16 10h6m-3-3v6'/>"),
        Profile=>glyph!("<circle cx='12' cy='12' r='9.8'/><circle cx='12' cy='9.4' r='3.2' fill='white' fill-opacity='.22'/><path d='M5.8 19.3c.9-5.3 11.5-5.3 12.4 0Q12 24 5.8 19.3Z' fill='white' fill-opacity='.35'/>"),
        User=>glyph!("<circle cx='12' cy='7.3' r='4.4' fill='white' fill-opacity='.28'/><path d='M4.2 19.3c.7-6.6 14.9-6.6 15.6 0Q20 21 18 21H6q-2 0-1.8-1.7Z' fill='white' fill-opacity='.25'/>"),
        Bubble|Thread=>glyph!("<path d='M2 11C2 5.4 6 2.8 12 2.8S22 5.4 22 11s-4 8.3-10 8.3q-1.6 0-2.7-.2L4 21l.9-4.4A7.7 7.7 0 0 1 2 11Z' fill='white' fill-opacity='.18'/><path d='M7.5 9.6h9M7.5 13h5'/>"),
        Threads|Forum=>glyph!("<path d='M2.3 7.5q0-5 5.5-5h4.8q5 0 5 5v2.2q0 5-5 5H9.2L4 17.4l.4-3.6q-2.1-1.1-2.1-4Z' fill='white' fill-opacity='.23'/><path d='M21 9q1.1 1.1 1.1 3v2q0 2.4-2.1 3.5l.4 4-5.3-2.6H11M6.7 8.7h6.6'/>"),
        Servers=>glyph!("<rect x='2.5' y='3' width='19' height='7.5' rx='3' fill='white' fill-opacity='.28'/><rect x='2.5' y='13.5' width='19' height='7.5' rx='3' fill='white' fill-opacity='.13'/><path d='M6.5 6.8h.1m-.1 10.4h.1m8-10.4h3m-3 10.4h3'/>"),
        Bell=>glyph!("<path d='M5.5 8a6.5 6.5 0 0 1 13 0c0 3.7 1 5.2 2.1 7.1q1.3 2.4-1.7 2.4H5.1q-3 0-1.7-2.4C4.5 13.2 5.5 11.7 5.5 8Z' fill='white' fill-opacity='.23'/><path d='M9.3 20.6q2.7 2.9 5.4 0'/>"),
        BellSlash=>glyph!("<path d='M8.8 3a6.5 6.5 0 0 1 9.7 5q0 3.7 1.7 6.5M5.5 7.7c0 4-1 5.5-2.1 7.4q-1.3 2.4 1.7 2.4H17M9.3 20.6q2.7 2.9 5.4 0M3 3l18 18'/>"),
        Smile=>glyph!("<circle cx='12' cy='12' r='9.6' fill='white' fill-opacity='.17'/><path d='M8.5 9.5v.6m7-.6v.6' stroke-width='2.6'/><path d='M7.6 14.2q4.4 5.6 8.8 0'/>"),
        Sticker=>glyph!("<path d='M3 9q0-6 6-6h6q6 0 6 6v5.2L14.2 21H9q-6 0-6-6Z' fill='white' fill-opacity='.25'/><path d='M14.2 21v-3.5q0-3.3 3.3-3.3H21M7.8 8.2v.5m5-.5v.5M8 12q2.2 2 4.4 0'/>"),
        More=>glyph!("<path d='M4.2 12h.2m7.5 0h.2m7.5 0h.2' stroke-width='4'/>"),
        MoreVertical=>glyph!("<path d='M12 4.2v.2m0 7.5v.2m0 7.5v.2' stroke-width='4'/>"),
        Hash=>glyph!("<path d='M9.8 3 6.9 21M17.1 3l-2.9 18M4 8h17M3 16h17' stroke-width='2.4'/>"),
        Reply=>glyph!("<path d='M10.5 4 2 11.8l8.5 7.3v-4.7c5.8 0 8.6 1.6 11.4 5C21 12.2 17.8 9 10.5 8.5Z' fill='white' fill-opacity='.24'/>"),
        Sparkle=>glyph!("<path d='M10 4.6c.6 5.5 3.2 8.3 8 8.9-4.8.9-7.4 3.6-8 8.6-.9-5-3.2-7.7-8.2-8.6 5-.6 7.3-3.4 8.2-8.9Z' fill='white' fill-opacity='.28'/><path d='M18.5 2v6m-3-3h6'/>"),
        Close=>glyph!("<path d='M5 5l14 14m0-14L5 19' stroke-width='2.35'/>"),
        Check=>glyph!("<path d='m3.6 12.2 5.6 5.4L20.5 6.4' stroke-width='2.6'/>"),
        ChevronDown=>glyph!("<path d='m5 9 7 7 7-7' stroke-width='2.3'/>"),
        ChevronRight=>glyph!("<path d='m9 5 7 7-7 7' stroke-width='2.3'/>"),
        CaretLeft=>glyph!("<path d='m15 5-7 7 7 7' stroke-width='2.3'/>"),
        ArrowLeft=>glyph!("<path d='M21 12H3m8-8-8 8 8 8'/>"),
        ArrowRight=>glyph!("<path d='M3 12h18m-8-8 8 8-8 8'/>"),
        ArrowUp=>glyph!("<path d='M12 21V3m-8 8 8-8 8 8'/>"),
        ArrowDown=>glyph!("<path d='M12 3v18m-8-8 8 8 8-8'/>"),
        Reload=>glyph!("<path d='M20.5 9a9 9 0 1 0-.9 8M21 3.4V9h-5.6'/>"),
        Sliders=>glyph!("<path d='M3 7h3m6 0h9M3 17h9m6 0h3'/><circle cx='9' cy='7' r='3' fill='white' fill-opacity='.29'/><circle cx='15' cy='17' r='3' fill='white' fill-opacity='.29'/>"),
        Pencil=>glyph!("<path d='m3 21 1-5L16.6 3.4q2-2 4 0 2 2 0 4L8 20Z' fill='white' fill-opacity='.22'/><path d='m14.6 5.4 4 4M13 21h8'/>"),
        Trash=>glyph!("<path d='M5 6h14l-.9 13q-.1 2.6-3 2.6H8.9q-2.9 0-3-2.6Z' fill='white' fill-opacity='.18'/><path d='M3 6h18M8 6V4q0-1.7 2-1.7h4q2 0 2 1.7v2M10 10v7m4-7v7'/>"),
        Lock=>glyph!("<rect x='4' y='10' width='16' height='11.4' rx='3.3' fill='white' fill-opacity='.23'/><path d='M7 10V7.5a5 5 0 0 1 10 0V10m-5 4.5V17'/>"),
        Apps=>glyph!("<rect x='3' y='3' width='7' height='7' rx='2.5' fill='white' fill-opacity='.36'/><rect x='14' y='14' width='7' height='7' rx='2.5' fill='white' fill-opacity='.36'/><rect x='3' y='14' width='7' height='7' rx='2.5'/><circle cx='17.5' cy='6.5' r='3.7'/>"),
        _=>return None,
    })
}

#[test]
fn xcord_symbols_render_at_both_weight_limits(){
    let mut count=0;
    for icon in Icon::ALL{
        let Some(svg)=xcord_asset(icon) else{continue};
        count+=1;
        for weight in [0,31]{
            let pixels=raster_icon(svg,weight).expect("valid X-Cord vector glyph");
            assert!(pixels.pixels().iter().filter(|px|px.alpha()>160).count()>70,"empty glyph {icon:?}");
        }
    }
    assert!(count>=45);
    assert!(xcord_asset(Icon::XCord).is_none());
}

fn vector_asset(icon: Icon, pack: u8) -> Option<&'static str> {
    if pack == XCORD_PACK {
        return xcord_asset(icon);
    }
    if pack == 0 {
        return bootstrap(icon);
    }
    Some(match icon {
        Icon::ChevronDown => include_str!("../../../assets/lucide/chevron-down.svg"),
        Icon::ChevronRight => include_str!("../../../assets/lucide/chevron-right.svg"),
        Icon::Gear => include_str!("../../../assets/lucide/settings.svg"),
        Icon::Microphone => include_str!("../../../assets/lucide/mic.svg"),
        Icon::MicrophoneSlash => include_str!("../../../assets/lucide/mic-off.svg"),
        Icon::Headphones => include_str!("../../../assets/lucide/headphones.svg"),
        Icon::HeadphonesSlash => include_str!("../../../assets/lucide/headphone-off.svg"),
        Icon::Pin => include_str!("../../../assets/lucide/pin.svg"),
        Icon::People => include_str!("../../../assets/lucide/users.svg"),
        Icon::AddPeople => include_str!("../../../assets/lucide/user-plus.svg"),
        Icon::Profile => include_str!("../../../assets/lucide/circle-user-round.svg"),
        Icon::Search => include_str!("../../../assets/lucide/search.svg"),
        Icon::Plus => include_str!("../../../assets/lucide/plus.svg"),
        Icon::Smile => include_str!("../../../assets/lucide/smile.svg"),
        Icon::Bell => include_str!("../../../assets/lucide/bell.svg"),
        Icon::Phone => include_str!("../../../assets/lucide/phone.svg"),
        Icon::InCall => include_str!("../../../assets/lucide/phone-call.svg"),
        Icon::HangUp => include_str!("../../../assets/lucide/phone-off.svg"),
        Icon::Video => include_str!("../../../assets/lucide/video.svg"),
        Icon::VideoSlash => include_str!("../../../assets/lucide/video-off.svg"),
        Icon::ScreenShare => include_str!("../../../assets/lucide/screen-share.svg"),
        Icon::StopScreenShare => include_str!("../../../assets/lucide/screen-share-off.svg"),
        Icon::Soundboard => include_str!("../../../assets/lucide/audio-lines.svg"),
        Icon::Reply => include_str!("../../../assets/lucide/reply.svg"),
        Icon::Pencil => include_str!("../../../assets/lucide/pencil.svg"),
        Icon::More => include_str!("../../../assets/lucide/ellipsis.svg"),
        Icon::Inbox => include_str!("../../../assets/lucide/inbox.svg"),
        Icon::Help => include_str!("../../../assets/lucide/circle-help.svg"),
        Icon::Reload => include_str!("../../../assets/lucide/refresh-cw.svg"),
        Icon::Speaker => include_str!("../../../assets/lucide/volume-2.svg"),
        Icon::Send => include_str!("../../../assets/lucide/send.svg"),
        Icon::Attach => include_str!("../../../assets/lucide/circle-plus.svg"),
        Icon::Close => include_str!("../../../assets/lucide/x.svg"),
        Icon::Sticker => include_str!("../../../assets/lucide/sticker.svg"),
        Icon::User => include_str!("../../../assets/lucide/user.svg"),
        Icon::Copy => include_str!("../../../assets/lucide/copy.svg"),
        Icon::Link => include_str!("../../../assets/lucide/link.svg"),
        Icon::Trash => include_str!("../../../assets/lucide/trash-2.svg"),
        Icon::External => include_str!("../../../assets/lucide/external-link.svg"),
        Icon::Activities => include_str!("../../../assets/lucide/shapes.svg"),
        Icon::Threads => include_str!("../../../assets/lucide/messages-square.svg"),
        Icon::Hash => include_str!("../../../assets/lucide/hash.svg"),
        Icon::Forum => include_str!("../../../assets/lucide/messages-square.svg"),
        Icon::GameController => include_str!("../../../assets/lucide/gamepad-2.svg"),
        Icon::Television => include_str!("../../../assets/lucide/tv.svg"),
        Icon::Globe => include_str!("../../../assets/lucide/globe.svg"),
        Icon::Verified => include_str!("../../../assets/lucide/badge-check.svg"),
        Icon::Calendar => include_str!("../../../assets/lucide/calendar.svg"),
        Icon::File => include_str!("../../../assets/lucide/file.svg"),
        Icon::FileImage => include_str!("../../../assets/lucide/file-image.svg"),
        Icon::FilePdf => include_str!("../../../assets/lucide/file-text.svg"),
        Icon::FileZip => include_str!("../../../assets/lucide/file-archive.svg"),
        Icon::FileText => include_str!("../../../assets/lucide/file-text.svg"),
        Icon::FileCode => include_str!("../../../assets/lucide/file-code.svg"),
        Icon::FileAudio => include_str!("../../../assets/lucide/file-audio.svg"),
        Icon::FileVideo => include_str!("../../../assets/lucide/file-video.svg"),
        Icon::ArrowDown => include_str!("../../../assets/lucide/arrow-down.svg"),
        Icon::ArrowUp => include_str!("../../../assets/lucide/arrow-up.svg"),
        Icon::Check => include_str!("../../../assets/lucide/check.svg"),
        Icon::Star => include_str!("../../../assets/lucide/star.svg"),
        Icon::StarFill => include_str!("../../../assets/lucide/star-solid.svg"),
        Icon::Fire => include_str!("../../../assets/lucide/flame.svg"),
        Icon::ArrowLeft => include_str!("../../../assets/lucide/arrow-left.svg"),
        Icon::Folder => include_str!("../../../assets/lucide/folder.svg"),
        Icon::FolderOpen => include_str!("../../../assets/lucide/folder-open.svg"),
        Icon::CaretLeft => include_str!("../../../assets/lucide/chevron-left.svg"),
        Icon::Download => include_str!("../../../assets/lucide/download.svg"),
        Icon::ArrowRight => include_str!("../../../assets/lucide/arrow-right.svg"),
        Icon::Image => include_str!("../../../assets/lucide/image.svg"),
        Icon::Sparkle => include_str!("../../../assets/lucide/sparkles.svg"),
        Icon::Compass => include_str!("../../../assets/lucide/compass.svg"),
        Icon::Megaphone => include_str!("../../../assets/lucide/megaphone.svg"),
        Icon::ShieldWarning => include_str!("../../../assets/lucide/shield-alert.svg"),
        Icon::Crown => include_str!("../../../assets/lucide/crown.svg"),
        Icon::ChartBar => include_str!("../../../assets/lucide/chart-no-axes-column.svg"),
        Icon::ShoppingCart => include_str!("../../../assets/lucide/shopping-cart.svg"),
        Icon::Lock => include_str!("../../../assets/lucide/lock.svg"),
        Icon::EyeSlash => include_str!("../../../assets/lucide/eye-off.svg"),
        Icon::Sliders => include_str!("../../../assets/lucide/sliders-horizontal.svg"),
        Icon::SortArrows => include_str!("../../../assets/lucide/arrow-up-down.svg"),
        Icon::Thread => include_str!("../../../assets/lucide/message-square-text.svg"),
        Icon::DeviceMobile => include_str!("../../../assets/lucide/smartphone.svg"),
        Icon::Servers => include_str!("../../../assets/lucide/server.svg"),
        Icon::Fullscreen => include_str!("../../../assets/lucide/maximize.svg"),
        Icon::Cut => include_str!("../../../assets/lucide/scissors.svg"),
        Icon::Paste => include_str!("../../../assets/lucide/clipboard-paste.svg"),
        Icon::SelectAll => include_str!("../../../assets/lucide/square-dashed.svg"),
        Icon::Eye => include_str!("../../../assets/lucide/eye.svg"),
        Icon::Gavel => include_str!("../../../assets/lucide/gavel.svg"),
        Icon::Shield => include_str!("../../../assets/lucide/shield.svg"),
        Icon::MoreVertical => include_str!("../../../assets/lucide/ellipsis-vertical.svg"),
        Icon::Grip => include_str!("../../../assets/lucide/grip-vertical.svg"),
        Icon::Bookmark => include_str!("../../../assets/lucide/bookmark.svg"),
        Icon::Clock => include_str!("../../../assets/lucide/clock.svg"),
        Icon::Apps => include_str!("../../../assets/lucide/layout-grid.svg"),
        Icon::MarkUnread => include_str!("../../../assets/lucide/mail-open.svg"),
        Icon::Flag => include_str!("../../../assets/lucide/flag.svg"),
        Icon::Info => include_str!("../../../assets/lucide/info.svg"),
        Icon::Insights => include_str!("../../../assets/lucide/chart-line.svg"),
        Icon::CalendarPlus => include_str!("../../../assets/lucide/calendar-plus.svg"),
        Icon::FolderPlus => include_str!("../../../assets/lucide/folder-plus.svg"),
        Icon::AddRound => include_str!("../../../assets/lucide/circle-plus.svg"),
        Icon::Leave => include_str!("../../../assets/lucide/log-out.svg"),
        Icon::LockOpen => include_str!("../../../assets/lucide/lock-open.svg"),
        Icon::Puzzle => include_str!("../../../assets/lucide/puzzle.svg"),
        Icon::Bubble => include_str!("../../../assets/lucide/message-circle.svg"),
        Icon::BellSlash => include_str!("../../../assets/lucide/bell-off.svg"),
        Icon::Hand => include_str!("../../../assets/lucide/hand.svg"),
        Icon::Stage => include_str!("../../../assets/lucide/presentation.svg"),
        Icon::Boost => include_str!("../../../assets/lucide/rocket.svg"),
        Icon::Sync => include_str!("../../../assets/lucide/refresh-ccw.svg"),
        Icon::Envelope => include_str!("../../../assets/lucide/mail.svg"),
        Icon::Palette => include_str!("../../../assets/lucide/palette.svg"),
        Icon::Accessibility => include_str!("../../../assets/lucide/accessibility.svg"),
        Icon::Keyboard => include_str!("../../../assets/lucide/keyboard.svg"),
        Icon::Translate => include_str!("../../../assets/lucide/languages.svg"),
        Icon::Monitor => include_str!("../../../assets/lucide/monitor.svg"),
        Icon::IdBadge => include_str!("../../../assets/lucide/id-card.svg"),
        Icon::Forward => include_str!("../../../assets/lucide/forward.svg"),
        _ => return None,
    })
}
const VECTOR_EDGE: usize = 96;
const VECTOR_CELL: usize = VECTOR_EDGE + 4;
const VECTOR_COLUMNS: usize = 12;
const VECTOR_ROWS: usize = Icon::ALL.len().div_ceil(VECTOR_COLUMNS);

fn raster_icon(svg: &str, weight: u8) -> Option<resvg::tiny_skia::Pixmap> {
    let svg = svg.replace(
        "stroke-width=\"2\"",
        &format!("stroke-width=\"{}\"", 1.2 + f32::from(weight) * 0.06),
    );
    let tree = resvg::usvg::Tree::from_str(&svg, &Default::default()).ok()?;
    let side = VECTOR_EDGE as u32;
    let mut px = resvg::tiny_skia::Pixmap::new(side, side)?;
    let size = tree.size();
    let scale = side as f32 / size.width().max(size.height());
    let dx = (side as f32 - size.width() * scale) * 0.5;
    let dy = (side as f32 - size.height() * scale) * 0.5;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, dx, dy),
        &mut px.as_mut(),
    );
    Some(px)
}

fn vector_origin(icon: Icon) -> (usize, usize) {
    let idx = icon as usize;
    (
        idx % VECTOR_COLUMNS * VECTOR_CELL + 2,
        idx / VECTOR_COLUMNS * VECTOR_CELL + 2,
    )
}

// Upload a single, padded sheet for each built-in vector family. Missing glyphs
// fall back to the original atlas. Reuse the CPU image across window contexts.
fn vector_sheet(pack: u8, weight: u8) -> std::sync::Arc<ColorImage> {
    static XCORD: OnceLock<std::sync::Arc<ColorImage>> = OnceLock::new();
    static BOOTSTRAP: OnceLock<std::sync::Arc<ColorImage>> = OnceLock::new();
    static LUCIDE: OnceLock<std::sync::Arc<ColorImage>> = OnceLock::new();
    let build = || {
        let w = VECTOR_COLUMNS * VECTOR_CELL;
        let h = VECTOR_ROWS * VECTOR_CELL;
        let mut pixels = vec![Color32::TRANSPARENT; w * h];
        for icon in Icon::ALL {
            if let Some(px) = vector_asset(icon, pack).and_then(|svg| raster_icon(svg, weight)) {
                let (x, y) = vector_origin(icon);
                for (j, row) in px.pixels().chunks_exact(VECTOR_EDGE).enumerate() {
                    for (dst, src) in pixels[(y + j) * w + x..].iter_mut().zip(row) {
                        *dst = Color32::from_white_alpha(src.alpha());
                    }
                }
            }
        }
        std::sync::Arc::new(ColorImage::new([w, h], pixels))
    };
    if pack == XCORD_PACK {
        XCORD.get_or_init(build).clone()
    } else if pack == 0 {
        BOOTSTRAP.get_or_init(build).clone()
    } else {
        LUCIDE.get_or_init(build).clone()
    }
}
fn vector_icon(painter: &egui::Painter, icon: Icon, rect: Rect, color: Color32) -> Option<()> {
    let opts = design::optics();
    let pack = if crate::fluid::custom_icons() && xcord_asset(icon).is_some(){XCORD_PACK}else{opts[11]};
    if pack == 1 {
        return None;
    }
    let weight = if pack == 0 {
        design::OPTICS[12] / 8
    } else {
        opts[12] / 8
    };
    let face = Rect::from_center_size(rect.center(), Vec2::splat(rect.width().min(rect.height())))
        .round_to_pixels(painter.pixels_per_point());
    #[cfg(feature = "demo")]
    let preview = preview_svg(icon);
    #[cfg(not(feature = "demo"))]
    let preview: Option<&str> = None;
    let svg = preview.or_else(|| vector_asset(icon, pack))?;
    let ctx = painter.ctx();
    if preview.is_some() || weight != design::OPTICS[12] / 8 {
        // During drag, rasterize only the on-screen icons at the custom weight.
        let key = egui::Id::unique(("custom-vector", pack, icon as usize));
        let cached = ctx.data(|d| d.get_temp::<(u8, TextureHandle)>(key));
        let t = if let Some((_, t)) = cached.filter(|v| v.0 == weight) {
            t
        } else {
            let px = raster_icon(svg, weight)?;
            let rgba: Vec<_> = px
                .pixels()
                .iter()
                .flat_map(|p| [255, 255, 255, p.alpha()])
                .collect();
            let t = ctx.load_texture(
                "custom-vector",
                ColorImage::from_rgba_unmultiplied([VECTOR_EDGE; 2], &rgba),
                egui::TextureOptions::LINEAR,
            );
            ctx.data_mut(|d| d.insert_temp(key, (weight, t.clone())));
            t
        };
        painter.image(
            t.id(),
            face,
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            color,
        );
    } else {
        let key = egui::Id::unique(("xcord-vector-sheet", pack));
        let t = ctx
            .data(|d| d.get_temp::<TextureHandle>(key))
            .unwrap_or_else(|| {
                let t = ctx.load_texture(
                    "X-Cord icons",
                    egui::ImageData::Color(vector_sheet(pack, weight)),
                    egui::TextureOptions::LINEAR,
                );
                ctx.data_mut(|d| d.insert_temp(key, t.clone()));
                t
            });
        let (x, y) = vector_origin(icon);
        let dim = Vec2::new(
            (VECTOR_COLUMNS * VECTOR_CELL) as f32,
            (VECTOR_ROWS * VECTOR_CELL) as f32,
        );
        let uv = Rect::from_min_size(
            egui::pos2(x as f32 / dim.x, y as f32 / dim.y),
            Vec2::splat(VECTOR_EDGE as f32) / dim,
        );
        painter.image(t.id(), face, uv, color);
    }
    Some(())
}

pub fn paint(painter: &egui::Painter, icon: Icon, rect: Rect, color: Color32) {
	if vector_icon(painter, icon, rect, color).is_some() { return; }
	if icon == Icon::XCord {
		// The product mark is an original full-colour raster, shared with the installer.
		let key = egui::Id::unique("xcord-product-mark");
		let texture = painter
			.ctx()
			.data(|data| data.get_temp::<TextureHandle>(key))
			.unwrap_or_else(|| {
				let image =
					image::load_from_memory(include_bytes!("../../../assets/xcord/icon.png"))
						.expect("bundled X-Cord icon")
						.resize_exact(128, 128, image::imageops::FilterType::Lanczos3)
						.into_rgba8();
				let texture = painter.ctx().load_texture(
					"xcord-mark",
					ColorImage::from_rgba_unmultiplied([128, 128], &image),
					egui::TextureOptions::LINEAR,
				);
				painter
					.ctx()
					.data_mut(|data| data.insert_temp(key, texture.clone()));
				texture
			});
		painter.image(
			texture.id(),
			rect.expand(rect.width() * 0.12),
			Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
			Color32::WHITE,
		);
		return;
	}
	let size = rect.width().min(rect.height());
	let ppp = painter.pixels_per_point();
	let drawn = size * (CELL / GLYPH);
	let rect = Rect::from_center_size(rect.center(), Vec2::splat(drawn)).round_to_pixels(ppp);
	let cell = crate::resample::covering_edge(drawn * ppp, &LAYER_CELLS);
	let texture = layer(painter.ctx(), cell);
	let index = icon.cell();
	let col = (index % COLUMNS) as f32;
	let row = (index / COLUMNS) as f32;
	let rows = source_image().resolution()[1] as f32 / CELL;
	let mut uv = Rect::from_min_max(
		egui::pos2(col / COLUMNS as f32, row / rows),
		egui::pos2((col + 1.0) / COLUMNS as f32, (row + 1.0) / rows),
	);
	if icon == Icon::Forward {
		std::mem::swap(&mut uv.min.x, &mut uv.max.x);
	}
	painter.image(texture.id(), rect, uv, color);
}

pub fn atom(icon: Icon, size: f32, color: Color32) -> egui::Atom<'static> {
	egui::Atom::paint(Vec2::splat(size), move |ui, args| {
		paint(ui.painter(), icon, args.rect, color);
	})
}

pub fn channel(kind: u8) -> Icon {
	match kind {
		1 => Icon::Profile,
		3 => Icon::People,
		2 => Icon::Speaker,
		13 => Icon::Stage,
		5 => Icon::Megaphone,
		10..=12 => Icon::Threads,
		15 | 16 => Icon::Forum,
		_ => Icon::Hash,
	}
}

pub(crate) fn button_glyph_size(size: f32) -> f32 {
	let scale = if design::glass_on(design::GLASS_ICONS) {
		0.76
	} else {
		0.70
	};
	(size * scale * design::icon_scale() * f32::from(crate::workspace::style()[4]) / 100.)
		.min(size * 0.92)
}

fn glyph_on(fill: Color32) -> Color32 {
	if design::contrast(Color32::WHITE, fill) >= design::contrast(Color32::BLACK, fill) {
		Color32::WHITE
	} else {
		Color32::BLACK
	}
}

#[test]
fn active_glyph_contrast() {
	for r in (0..=255).step_by(15) {
		for g in (0..=255).step_by(15) {
			for b in (0..=255).step_by(15) {
				let fill = Color32::from_rgb(r, g, b);
				assert!(design::contrast(glyph_on(fill), fill) >= 4.5);
			}
		}
	}
}

fn button_radius(rect: Rect) -> f32 {
	if design::matte() {
		f32::from(crate::workspace::style()[2]).min(rect.height() * 0.5)
	} else {
		design::button_radius(rect)
	}
}

// Keep the centre opaque so that custom wallpapers cannot erase an active glyph.
pub(crate) fn active_face(ui: &egui::Ui, response: &Response, tint: Color32) -> Color32 {
	let rect = response.rect.shrink(1.0);
	let radius = button_radius(rect);
	let hot = response.hovered() || response.has_focus();
	let fill = design::mix(
		tint.to_opaque(),
		Color32::WHITE,
		if hot { 0.14 } else { 0.0 },
	);
	let ink = glyph_on(fill);
	if crate::fluid::enabled() {
		crate::fluid::surface(ui, response, rect, radius, fill, tint, true);
	} else {
		let edge = if response.has_focus() {
			egui::Stroke::new(2., ink)
		} else {
			let outline = if design::glass_on(design::GLASS_ICONS) {
				f32::from(design::glass_outline()) / 145.
			} else {
				1.
			};
			egui::Stroke::new(
				1.,
				ink.gamma_multiply(outline * if hot { 0.32 } else { 0.15 }),
			)
		};
		ui.painter()
			.rect(rect, radius, fill, edge, egui::StrokeKind::Inside);
	}
	ink
}

// Call controls may sit directly on a video. Keep the opaque backplate
// even when the regular toolbar is set to the bare icon style.
pub(crate) fn action_face(ui: &egui::Ui, response: &Response, active: bool) {
	control_face(ui, response, active, true);
}

fn control_face(ui: &egui::Ui, response: &Response, active: bool, on_video: bool) {
	let hot = response.enabled() && (response.hovered() || response.has_focus());
	let rect = response.rect.shrink(1.);
	let p = design::palette(ui);
	let radius = button_radius(rect);
	let matte = design::matte();
	let style = crate::workspace::style()[3];
	let fluid = crate::fluid::enabled();
	if matte && !on_video && !active && !hot && style != 1 {
		if style == 2 {
			ui.painter()
				.rect_stroke(rect, radius, (1., p.border), egui::StrokeKind::Inside);
		}
		return;
	}
	if fluid {
		let accent = if active { p.danger } else { p.accent };
		let base = design::mix(p.chat, p.raised, if on_video { 0.84 } else { 0.62 }).to_opaque();
		let fill = if active {
			design::mix(base, accent, 0.09)
		} else {
			base
		};
		crate::fluid::surface(ui, response, rect, radius, fill, accent, active);
		return;
	}
	if matte {
		let fill = if active {
			p.selected
		} else if hot {
			p.hover
		} else {
			p.raised
		};
		ui.painter().rect_filled(rect, radius, fill);
		if style == 2 && !response.has_focus() {
			let edge = if hot || active { p.accent } else { p.border };
			ui.painter()
				.rect_stroke(rect, radius, (1., edge), egui::StrokeKind::Inside);
		}
	} else if design::glass_on(design::GLASS_ICONS) {
		// lens already paints its own rim using the user's outline setting.
		design::lens(ui, rect, hot, active, true);
	} else if hot {
		ui.painter().rect_filled(rect, 6, p.hover);
	}
	if response.has_focus() {
		ui.painter()
			.rect_stroke(rect, radius, (2., p.text_strong), egui::StrokeKind::Inside);
	}
}

fn idle_ink(p: &design::Palette, response: &Response) -> Color32 {
	if response.hovered() || response.has_focus() {
		p.text_strong
	} else {
		design::mix(p.text, p.muted, 0.32)
	}
}

pub fn button(ui: &mut egui::Ui, icon: Icon, size: f32, label: &str) -> Response {
	button_with_tooltip(ui, icon, size, label, false)
}

pub(crate) fn button_immediate(ui: &mut egui::Ui, icon: Icon, size: f32, label: &str) -> Response {
	button_with_tooltip(ui, icon, size, label, true)
}

pub(crate) fn immediate_tooltip(response: Response, label: &str) -> Response {
	if (response.hovered() || response.has_focus())
		&& !response.ctx.input(|input| input.pointer.any_down())
		&& !egui::Popup::is_any_open(&response.ctx)
	{
		egui::Tooltip::for_widget(&response).show(|ui| {
			ui.label(label);
		});
	}
	response
}

fn button_with_tooltip(
	ui: &mut egui::Ui,
	icon: Icon,
	size: f32,
	label: &str,
	immediate: bool,
) -> Response {
	let label = crate::i18n::translate_if_key(label);
	let colors = design::palette(ui);
	let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
	let material = crate::fluid::enabled();
	let send = icon == Icon::Send
		&& ui.is_enabled()
		&& (material || design::matte() || design::glass_on(design::GLASS_ICONS));
	if !send {
		control_face(ui, &response, false, false);
	}
	let launch = if send && !material && crate::scene::active() {
		ui.ctx().animate_bool_with_time(
			response.id.with("launch"),
			response.hovered() || response.has_focus(),
			crate::motion::time(ui.ctx(), 0.14),
		)
	} else {
		0.
	};
	let color = if send && !material && crate::scene::active() {
		let c = design::mix(
			crate::scene::tone(),
			egui::Color32::WHITE,
			0.12 + 0.22 * launch,
		);
		ui.painter()
			.rect_filled(rect.shrink(1.5 - launch), crate::scene::state()[7], c);
		glyph_on(c)
	} else if send {
		active_face(
			ui,
			&response,
			if material && crate::scene::active() {
				crate::scene::tone()
			} else {
				colors.accent
			},
		)
	} else if !ui.is_enabled() {
		colors.muted.gamma_multiply(0.5)
	} else if icon == Icon::Trash
		|| material
			&& matches!(
				icon,
				Icon::HangUp
					| Icon::MicrophoneSlash
					| Icon::HeadphonesSlash
					| Icon::VideoSlash
					| Icon::StopScreenShare
			) {
		colors.danger
	} else {
		idle_ink(&colors, &response)
	};
	paint(
		ui.painter(),
		icon,
		crate::fluid::glyph_rect(
			&response,
			Rect::from_center_size(
				rect.center() + egui::vec2(1.8, -1.8) * launch,
				Vec2::splat(button_glyph_size(size)),
			),
		),
		color,
	);
	response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label));
	if immediate {
		immediate_tooltip(response, &label)
	} else {
		response.on_hover_text(&label)
	}
}

pub fn toggle(ui: &mut egui::Ui, icon: Icon, size: f32, active: bool, label: &str) -> Response {
	let label = crate::i18n::translate_if_key(label);
	let colors = design::palette(ui);
	let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
	let material = crate::fluid::enabled();
	let filled = active && (material || design::matte() || design::glass_on(design::GLASS_ICONS));
	if !filled {
		control_face(ui, &response, active, false);
	}
	let color = if filled {
		let destructive = matches!(
			icon,
			Icon::MicrophoneSlash
				| Icon::HeadphonesSlash
				| Icon::VideoSlash
				| Icon::StopScreenShare
				| Icon::HangUp
		);
		active_face(
			ui,
			&response,
			if destructive {
				colors.danger
			} else {
				colors.accent
			},
		)
	} else if !ui.is_enabled() {
		colors.muted
	} else if active {
		colors.text_strong
	} else {
		idle_ink(&colors, &response)
	};
	paint(
		ui.painter(),
		icon,
		crate::fluid::glyph_rect(
			&response,
			Rect::from_center_size(rect.center(), Vec2::splat(button_glyph_size(size))),
		),
		color,
	);
	response.widget_info(|| {
		egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), active, &label)
	});
	response.on_hover_text(&label)
}

pub fn inline(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> Rect {
	let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
	paint(ui.painter(), icon, rect, color);
	rect
}
