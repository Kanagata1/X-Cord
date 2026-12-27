
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod runtime;
pub use runtime::invoke;
mod rich_presence;
pub use rich_presence::*;
mod discovery;
pub use discovery::*;
mod conversation_activity;
pub use conversation_activity::*;
mod message_content;
pub use message_content::*;
mod forum_data;
pub use forum_data::*;
mod channel_metadata;
pub use channel_metadata::*;
mod member_details;
pub use member_details::*;
mod app;
pub use app::*;
mod extended;
pub use extended::*;
mod start_screen;
pub use start_screen::*;
mod interface_ui;
pub use interface_ui::*;

pub const API_VERSION: u32 = 1;
pub const MAX_PACKAGE_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_MODULE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_BACKGROUND_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_PREVIEW_BYTES: usize = 256 * 1024;
pub const MAX_CATALOG_BYTES: usize = 1024 * 1024;
pub const MAX_IO_BYTES: usize = 256 * 1024;
pub const MAX_EVENT_CONTENT_BYTES: usize = 16 * 1024;
pub const MAX_STORAGE_BYTES: usize = 1024 * 1024;
pub const MAX_PLUGINS: usize = 8;
pub const MAX_PANEL_ELEMENTS: usize = 64;
pub const MAX_CAPABILITIES: usize = 64;
pub const TICK_MIN_INTERVAL_MS: u64 = 250;

#[derive(Debug, thiserror::Error)]
pub enum Error {
	#[error("Extension exceeds its resource limit")]
	Limit,
	#[error("Invalid extension document")]
	Invalid,
	#[error("Unsupported extension API version")]
	Version,
	#[error("Extension capability was not granted")]
	Capability,
	#[error("Invalid or unsupported WebAssembly module")]
	Module,
	#[error("Extension execution could not start; check its Wasm exports and runtime requirements")]
	Execution,
	#[error("Extension exhausted its execution fuel; reduce handler work or requested data")]
	Fuel,
	#[error(
		"Extension memory or table allocation failed; reduce allocations within the sandbox limits"
	)]
	Memory,
	#[error("Extension exhausted its call stack; reduce recursion and stack allocations")]
	Stack,
	#[error(
		"Extension handler trapped; check for panics, invalid memory access or arithmetic errors"
	)]
	Trap,
	#[error("Extension input is invalid; check the action and input field schema")]
	Input,
	#[error(
		"Extension input exceeds its limits; reduce requested data, form values or saved storage"
	)]
	InputLimit,
	#[error("Extension response exceeds its limits; reduce panel elements, text or saved storage")]
	OutputLimit,
	#[error("Extension returned no response; check SDK input decoding and output serialization")]
	Handler,
	#[error("Extension returned an invalid response; check the output JSON schema and ABI buffer")]
	Output,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionKind {
	Plugin,
	Theme,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
	RichPresence,
	RelationshipControl,
	AccountControl,
	AudioSettings,
	VoiceConnect,
	CameraControl,

	MessageSend,
	MessageManage,
	ReactionsControl,
	ReadStateControl,
	ThreadsControl,
	ChannelControl,
	ServerControl,
	RoleControl,
	ModerationControl,
	MediaControl,
	ActionFeedback,
	DataQueries,
	MessagingSettings,
	GuildFolders,

	MessageContent,
	ForumData,
	ConversationActivity,
	ChannelMetadata,
	MemberDetails,
	SelectedMessage,
	Composer,
	Storage,
	DeletedMessages,
	ImageSharing,
	Appearance,
	MessageEvents,
	AppContext,
	ChannelDirectory,
	Timeline,
	Members,
	Presence,
	VoiceState,
	ReadState,
	LocalSettings,
	NotificationSettings,
	Navigation,
	LocalNotices,
	ClipboardWrite,
	VoiceControl,
	AppEvents,
	AccountProfile,
	GuildDirectory,
	ChannelDetails,
	DataEvents,
	MessageDetails,
	Relationships,
	ExternalNavigation,
	ContextMenus,
	InterfaceTweaks,
	InterfaceUi,
	StartScreen,
	LocalMessages,
	BackgroundEffects,
	MessageAlternatives,
	ComposerStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceTweak {
	StaticTypingIndicator,
	PlainProfiles,
	ExpandedRoles,
	HiddenRequestCounts,
	OnePingPerDirectMessage,
	HiddenBlockedMessages,
	HiddenProfileNotes,
	LargeStreamPreview,
	DoubleClickReplyEdit,
	SingleOpenFolder,
	ForumListView,
	ForumGalleryView,
	ForumSortByActivity,
	ForumSortByCreation,
	SilentTyping,
	TypingRoleColors,
	UserMentionRoleColors,
	GifFavoritesFirst,
	DirectUploadButton,
	CleanOutgoingLinks,
	AnonymousUploadNames,
	CopyEmojiMarkup,
	ReverseImageSearch,
	ThinDarkText,
	LightText,
}

impl InterfaceTweak {
	pub const ALL: &'static [Self] = &[
		Self::StaticTypingIndicator,
		Self::PlainProfiles,
		Self::ExpandedRoles,
		Self::HiddenRequestCounts,
		Self::OnePingPerDirectMessage,
		Self::HiddenBlockedMessages,
		Self::HiddenProfileNotes,
		Self::LargeStreamPreview,
		Self::DoubleClickReplyEdit,
		Self::SingleOpenFolder,
		Self::ForumListView,
		Self::ForumGalleryView,
		Self::ForumSortByActivity,
		Self::ForumSortByCreation,
		Self::SilentTyping,
		Self::TypingRoleColors,
		Self::UserMentionRoleColors,
		Self::GifFavoritesFirst,
		Self::DirectUploadButton,
		Self::CleanOutgoingLinks,
		Self::AnonymousUploadNames,
		Self::CopyEmojiMarkup,
		Self::ReverseImageSearch,
		Self::ThinDarkText,
		Self::LightText,
	];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
	Message,
	Composer,
	Panel,
	Activation,
	MessageEvent,
	AppEvent,
	Tick,
	User,
	Channel,
	Server,
	Role,
	Draft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hook {
	Draft,
}

impl Surface {
	pub fn is_context_menu(self) -> bool {
		matches!(self, Self::User | Self::Channel | Self::Server | Self::Role)
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
	Top,
	#[default]
	AfterCopy,
	Bottom,
	Toolbar,
	Bar,
	Tools,
}

impl Placement {
	pub fn fits(self, surface: Surface) -> bool {
		match self {
			Self::Top | Self::AfterCopy | Self::Bottom => {
				surface == Surface::Message || surface.is_context_menu()
			}
			Self::Toolbar => surface == Surface::Message,
			Self::Bar | Self::Tools => surface == Surface::Composer,
		}
	}
}

pub const MAX_ACTION_ICON_BYTES: usize = 8 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
	pub id: String,
	pub label: String,
	pub surface: Surface,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub icon: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub placement: Option<Placement>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub menu: Option<String>,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub toggle: bool,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub icon_on: Option<String>,
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub needs_draft: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
	pub api_version: u32,
	pub id: String,
	pub name: String,
	pub version: String,
	#[serde(default)]
	pub author: String,
	#[serde(default)]
	pub source: String,
	pub kind: ExtensionKind,
	#[serde(default)]
	pub capabilities: Vec<Capability>,
	#[serde(default)]
	pub actions: Vec<Action>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemePalette {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub background: Option<Background>,
	#[serde(default)]
	pub colors: BTreeMap<String, String>,
	#[serde(default)]
	pub backdrop: Option<[String; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Background {
	pub opacity: u8,
	pub fit: BackgroundFit,
	pub target: BackgroundTarget,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub sections: Option<SectionOpacity>,
}

impl Default for Background {
	fn default() -> Self {
		Self {
			opacity: 25,
			fit: BackgroundFit::Cover,
			target: BackgroundTarget::Window,
			sections: None,
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SectionOpacity {
	pub top_bar: u8,
	pub server_list: u8,
	pub channel_list: u8,
	pub message_list: u8,
	pub member_list: u8,
	pub composer: u8,
}
impl Default for SectionOpacity {
	fn default() -> Self {
		Self {
			top_bar: 85,
			server_list: 85,
			channel_list: 85,
			message_list: 75,
			member_list: 85,
			composer: 90,
		}
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundFit {
	#[default]
	Cover,
	Contain,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundTarget {
	#[default]
	Window,
	Chat,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
	#[serde(default)]
	pub light: ThemePalette,
	#[serde(default)]
	pub dark: ThemePalette,
	#[serde(default)]
	pub style: ThemeStyle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThemeStyle {
	#[serde(skip_serializing_if = "Option::is_none")]
	pub transparency_blur: Option<bool>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub transparency: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub blur: Option<u8>,
	#[serde(skip_serializing)]
	pub transparent_all: Option<bool>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub body_size: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub heading_size: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub button_size: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub icon_size: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub small_size: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub monospace_size: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub item_spacing: Option<[u8; 2]>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub button_padding: Option<[u8; 2]>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub control_height: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub widget_radius: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub window_radius: Option<u8>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub menu_radius: Option<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub background_image: Vec<u8>,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub cover_image: Vec<u8>,
	pub manifest: Manifest,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub theme: Option<Theme>,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub wasm: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
	pub api_version: u32,
	pub entries: Vec<CatalogEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogEntry {
	#[serde(default)]
	pub description: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub preview: Option<Preview>,
	pub manifest: Manifest,
	pub release_url: String,
	pub sha256: String,
	pub download_bytes: u64,
	pub source_commit: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preview {
	pub url: String,
	pub sha256: String,
	pub download_bytes: u64,
}

impl Preview {
	pub fn validate(&self) -> Result<(), Error> {
		if !valid_https_url(&self.url)
			|| self.sha256.len() != 64
			|| !self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
			|| self.download_bytes == 0
			|| self.download_bytes > MAX_PREVIEW_BYTES as u64
		{
			return Err(Error::Invalid);
		}
		Ok(())
	}
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invocation {
	pub action: String,
	#[serde(default)]
	pub selected_message: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub selected_message_ref: Option<Box<SelectedMessageRef>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub menu_target: Option<Box<MenuTarget>>,
	#[serde(default)]
	pub composer: Option<String>,
	#[serde(default)]
	pub storage: Option<String>,
	#[serde(default)]
	pub values: BTreeMap<String, String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub message_event: Option<Box<MessageEvent>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub app: Option<Box<AppSnapshot>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub app_event: Option<AppEventKind>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub action_result: Option<ActionResult>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub queries: Option<Box<QuerySnapshot>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub messaging_settings: Option<Box<MessagingSettingsSnapshot>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub guild_folders: Option<Box<GuildFoldersSnapshot>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub tick_ms: Option<u64>,
	#[serde(default, skip_serializing_if = "interface_ui::is_false")]
	pub double_clicked: bool,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub hook: Option<Hook>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageEventKind {
	Create,
	Update,
	Delete,
	Shown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageEvent {
	pub kind: MessageEventKind,
	pub channel_id: String,
	pub message_id: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub author_id: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub content: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageAlternative {
	pub channel_id: String,
	pub message_id: String,
	pub text: String,
	pub note: String,
	#[serde(default)]
	pub show: bool,
}

pub const MAX_ALTERNATIVES: usize = 1;
pub const MAX_ALTERNATIVE_TEXT_BYTES: usize = 8 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedMessageRef {
	pub channel_id: String,
	pub message_id: String,
	pub author_id: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub guild_id: Option<String>,
}

impl SelectedMessageRef {
	pub fn validate(&self) -> Result<(), Error> {
		for id in [&self.channel_id, &self.message_id, &self.author_id]
			.into_iter()
			.chain(self.guild_id.iter())
		{
			app::entity_id(id)?;
		}
		Ok(())
	}
	pub fn bytes(&self) -> usize {
		self.channel_id.len()
			+ self.message_id.len()
			+ self.author_id.len()
			+ self.guild_id.as_ref().map_or(0, String::len)
	}
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MenuTarget {
	User {
		user_id: String,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		guild_id: Option<String>,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		channel_id: Option<String>,
	},
	Channel {
		channel_id: String,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		guild_id: Option<String>,
	},
	Server {
		guild_id: String,
	},
	Role {
		guild_id: String,
		role_id: String,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		user_id: Option<String>,
		name: String,
		color: u32,
	},
}

pub const MAX_ROLE_NAME_CHARS: usize = 100;

impl MenuTarget {
	pub fn surface(&self) -> Surface {
		match self {
			Self::User { .. } => Surface::User,
			Self::Channel { .. } => Surface::Channel,
			Self::Server { .. } => Surface::Server,
			Self::Role { .. } => Surface::Role,
		}
	}
	fn ids(&self) -> impl Iterator<Item = &String> {
		let (first, second, third) = match self {
			Self::User {
				user_id,
				guild_id,
				channel_id,
			} => (Some(user_id), guild_id.as_ref(), channel_id.as_ref()),
			Self::Channel {
				channel_id,
				guild_id,
			} => (Some(channel_id), guild_id.as_ref(), None),
			Self::Server { guild_id } => (Some(guild_id), None, None),
			Self::Role {
				guild_id,
				role_id,
				user_id,
				..
			} => (Some(guild_id), Some(role_id), user_id.as_ref()),
		};
		first.into_iter().chain(second).chain(third)
	}
	pub fn validate(&self) -> Result<(), Error> {
		self.ids().try_for_each(|id| app::entity_id(id))?;
		if let Self::Role { name, color, .. } = self
			&& (*color > 0xff_ffff
				|| name.chars().count() > MAX_ROLE_NAME_CHARS
				|| name.chars().any(char::is_control))
		{
			return Err(Error::Invalid);
		}
		Ok(())
	}
	pub fn bytes(&self) -> usize {
		let name = match self {
			Self::Role { name, .. } => name.len(),
			_ => 0,
		};
		self.ids().map(String::len).sum::<usize>() + name
	}
}

impl MessageEvent {
	pub fn validate(&self) -> Result<(), Error> {
		for id in [&self.channel_id, &self.message_id]
			.into_iter()
			.chain(self.author_id.iter())
		{
			app::entity_id(id)?;
		}
		if self
			.content
			.as_ref()
			.is_some_and(|content| content.len() > MAX_EVENT_CONTENT_BYTES)
		{
			return Err(Error::Limit);
		}
		match self.kind {
			MessageEventKind::Create | MessageEventKind::Shown
				if self.author_id.is_none() || self.content.is_none() =>
			{
				Err(Error::Invalid)
			}
			MessageEventKind::Delete if self.author_id.is_some() || self.content.is_some() => {
				Err(Error::Invalid)
			}
			_ => Ok(()),
		}
	}
}

pub const MAX_LOCAL_MESSAGE_BYTES: usize = 8 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalMessage {
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub channel_id: String,
	pub content: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Output {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub rich_presence: Option<RichPresenceUpdate>,
	#[serde(default)]
	pub image_sharing: bool,
	#[serde(default)]
	pub preserve_deleted_messages: bool,
	#[serde(default)]
	pub appearance: Option<Theme>,
	#[serde(default)]
	pub replacement: Option<String>,
	#[serde(default)]
	pub panel: Vec<Element>,
	#[serde(default)]
	pub storage: Option<String>,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub effects: Vec<HostEffect>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub interface_tweaks: Option<Vec<InterfaceTweak>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub interface_ui: Option<InterfaceUi>,
	#[serde(
		default,
		skip_serializing_if = "Option::is_none",
		deserialize_with = "start_screen::present"
	)]
	pub start_screen: Option<Option<StartScreen>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub local_message: Option<LocalMessage>,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub background_effects: Vec<HostEffect>,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub alternatives: Vec<MessageAlternative>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub composer_status: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Element {
	ActivityPreview {
		presence: Box<CustomRichPresence>,
	},
	Text {
		text: String,
	},
	Heading {
		text: String,
	},
	Separator,
	Row {
		children: Vec<Element>,
	},
	Button {
		id: String,
		label: String,
	},
	TextInput {
		id: String,
		label: String,
		value: String,
	},
	Checkbox {
		id: String,
		label: String,
		checked: bool,
	},
	Select {
		id: String,
		label: String,
		options: Vec<String>,
		value: String,
	},
	Slider {
		id: String,
		label: String,
		min: i32,
		max: i32,
		value: i32,
	},
}

pub fn valid_id(value: &str) -> bool {
	!value.is_empty()
		&& value.len() <= 64
		&& value
			.bytes()
			.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
		&& value.as_bytes()[0].is_ascii_alphanumeric()
		&& !matches!(
			value,
			"con"
				| "prn"
				| "aux"
				| "nul"
				| "com1"
				| "com2"
				| "com3"
				| "com4"
				| "com5"
				| "com6"
				| "com7"
				| "com8"
				| "com9"
				| "lpt1"
				| "lpt2"
				| "lpt3"
				| "lpt4"
				| "lpt5"
				| "lpt6"
				| "lpt7"
				| "lpt8"
				| "lpt9"
		)
}

pub fn valid_https_url(value: &str) -> bool {
	value.len() <= 2048
		&& !value
			.chars()
			.any(|c| c.is_control() || c.is_ascii_whitespace() || c == '\\')
		&& value.split_once("://").is_some_and(|(_, rest)| {
			!rest
				.split(['/', '?', '#'])
				.next()
				.unwrap_or_default()
				.contains('@')
		})
		&& url::Url::parse(value).is_ok_and(|url| {
			url.scheme() == "https"
				&& url.host_str().is_some()
				&& url.username().is_empty()
				&& url.password().is_none()
				// `url` reports the default HTTPS port as `None`, so this also rejects
				// every explicit port except the implicit or explicit 443.
				&& url.port().is_none()
		})
}

impl Manifest {
	pub fn validate(&self) -> Result<(), Error> {
		if self.api_version != API_VERSION {
			return Err(Error::Version);
		}
		if !valid_id(&self.id)
			|| !(valid_https_url(&self.source)
				|| self.source.is_empty())
		{
			return Err(Error::Invalid);
		}
		for value in [&self.name, &self.version] {
			if value.is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
				return Err(Error::Invalid);
			}
		}
		if self.capabilities.len() > MAX_CAPABILITIES || self.actions.len() > 16 {
			return Err(Error::Limit);
		}
		let mut capabilities = BTreeSet::new();
		if self.capabilities.iter().any(|c| !capabilities.insert(*c)) {
			return Err(Error::Invalid);
		}
		if capabilities.contains(&Capability::DataEvents)
			&& !capabilities.contains(&Capability::AppEvents)
		{
			return Err(Error::Capability);
		}
		if capabilities.contains(&Capability::ActionFeedback)
			&& (!capabilities.contains(&Capability::AppEvents)
				|| !self
					.actions
					.iter()
					.any(|action| action.surface == Surface::AppEvent))
		{
			return Err(Error::Capability);
		}
		if capabilities.contains(&Capability::DataQueries)
			&& (!capabilities.contains(&Capability::AppEvents)
				|| !self
					.actions
					.iter()
					.any(|action| action.surface == Surface::AppEvent))
		{
			return Err(Error::Capability);
		}
		for surface in [
			Surface::Activation,
			Surface::MessageEvent,
			Surface::AppEvent,
			Surface::Tick,
			Surface::Draft,
		] {
			if self
				.actions
				.iter()
				.filter(|action| action.surface == surface)
				.count()
				> 1
			{
				return Err(Error::Invalid);
			}
		}
		let mut ids = BTreeSet::new();
		for action in &self.actions {
			// The reserved interface-row action keeps the SDK's spelling.
			if !(valid_id(&action.id) || action.id == INTERFACE_CLICK_ACTION)
				|| !ids.insert(&action.id)
				|| action.label.is_empty()
				|| action.label.len() > 128
				|| action.label.chars().any(char::is_control)
				|| action.icon.as_deref().is_some_and(|svg| {
					svg.len() > MAX_ACTION_ICON_BYTES || !svg.trim_start().starts_with("<svg")
				})
				|| action
					.placement
					.is_some_and(|placement| !placement.fits(action.surface))
				|| action.menu.as_deref().is_some_and(|menu| {
					menu.is_empty()
						|| menu.len() > 64
						|| menu.chars().any(char::is_control)
						|| !(action.surface == Surface::Message || action.surface.is_context_menu())
				})
				|| (action.toggle && action.surface != Surface::Composer)
				|| action.icon_on.as_deref().is_some_and(|svg| {
					!action.toggle
						|| svg.len() > MAX_ACTION_ICON_BYTES
						|| !svg.trim_start().starts_with("<svg")
				})
				|| (action.needs_draft && action.surface != Surface::Composer)
			{
				return Err(Error::Invalid);
			}
			let required = match action.surface {
				Surface::Message => Some(Capability::SelectedMessage),
				Surface::Composer => Some(Capability::Composer),
				Surface::Panel => None,
				Surface::User | Surface::Channel | Surface::Server | Surface::Role => {
					Some(Capability::ContextMenus)
				}
				Surface::Activation => None,
				Surface::MessageEvent => Some(Capability::MessageEvents),
				Surface::AppEvent => Some(Capability::AppEvents),
				Surface::Tick => Some(Capability::Appearance),
				Surface::Draft => Some(Capability::Composer),
			};
			if required.is_some_and(|c| !capabilities.contains(&c)) {
				return Err(Error::Capability);
			}
			if action.surface == Surface::Draft
				&& !capabilities.contains(&Capability::ComposerStatus)
			{
				return Err(Error::Capability);
			}
		}
		if self.kind == ExtensionKind::Theme
			&& (!self.actions.is_empty() || !self.capabilities.is_empty())
		{
			return Err(Error::Invalid);
		}
		if self.kind == ExtensionKind::Plugin && self.actions.is_empty() {
			return Err(Error::Invalid);
		}
		Ok(())
	}
}

pub fn parse_color(value: &str) -> Result<[u8; 4], Error> {
	let bytes = value.as_bytes();
	if !matches!(bytes.len(), 7 | 9)
		|| bytes[0] != b'#'
		|| !bytes[1..].iter().all(u8::is_ascii_hexdigit)
	{
		return Err(Error::Invalid);
	}
	let mut rgba = [0, 0, 0, 255];
	for (i, pair) in bytes[1..].as_chunks::<2>().0.iter().enumerate() {
		let digit = |b: u8| {
			if b.is_ascii_digit() {
				b - b'0'
			} else {
				b.to_ascii_lowercase() - b'a' + 10
			}
		};
		rgba[i] = digit(pair[0]) * 16 + digit(pair[1]);
	}
	Ok(rgba)
}

impl Theme {
	pub fn overlay(&mut self, other: &Self) {
		for (base, overlay) in [
			(&mut self.light, &other.light),
			(&mut self.dark, &other.dark),
		] {
			base.colors.extend(overlay.colors.clone());
			base.background = overlay.background.or(base.background);
			if overlay.backdrop.is_some() {
				base.backdrop.clone_from(&overlay.backdrop);
			}
		}
		self.style.body_size = other.style.body_size.or(self.style.body_size);
		self.style.transparency_blur = other
			.style
			.transparency_blur
			.or(self.style.transparency_blur);
		self.style.transparency = other.style.transparency.or(self.style.transparency);
		self.style.blur = other.style.blur.or(self.style.blur);
		self.style.heading_size = other.style.heading_size.or(self.style.heading_size);
		self.style.button_size = other.style.button_size.or(self.style.button_size);
		self.style.icon_size = other.style.icon_size.or(self.style.icon_size);
		self.style.small_size = other.style.small_size.or(self.style.small_size);
		self.style.monospace_size = other.style.monospace_size.or(self.style.monospace_size);
		self.style.item_spacing = other.style.item_spacing.or(self.style.item_spacing);
		self.style.button_padding = other.style.button_padding.or(self.style.button_padding);
		self.style.control_height = other.style.control_height.or(self.style.control_height);
		self.style.widget_radius = other.style.widget_radius.or(self.style.widget_radius);
		self.style.window_radius = other.style.window_radius.or(self.style.window_radius);
		self.style.menu_radius = other.style.menu_radius.or(self.style.menu_radius);
	}

	pub fn validate(&self) -> Result<(), Error> {
		let style = self.style;
		if [style.transparency, style.blur]
			.into_iter()
			.flatten()
			.any(|value| value > 100)
			|| ![
				style.body_size,
				style.button_size,
				style.small_size,
				style.monospace_size,
			]
			.into_iter()
			.flatten()
			.all(|size| (10..=28).contains(&size))
			|| style
				.heading_size
				.is_some_and(|size| !(12..=40).contains(&size))
			|| style
				.icon_size
				.is_some_and(|size| !(16..=24).contains(&size))
			|| style
				.control_height
				.is_some_and(|size| !(24..=56).contains(&size))
			|| style
				.item_spacing
				.is_some_and(|sizes| sizes.into_iter().any(|size| size > 24))
			|| style
				.button_padding
				.is_some_and(|sizes| sizes.into_iter().any(|size| size > 24))
			|| [style.widget_radius, style.window_radius, style.menu_radius]
				.into_iter()
				.flatten()
				.any(|size| size > 24)
		{
			return Err(Error::Invalid);
		}
		const NAMES: &[&str] = &[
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
		for palette in [&self.light, &self.dark] {
			if palette.background.is_some_and(|background| {
				background.opacity > 100
					|| background.sections.is_some_and(|s| {
						[
							s.top_bar,
							s.server_list,
							s.channel_list,
							s.message_list,
							s.member_list,
							s.composer,
						]
						.into_iter()
						.any(|opacity| opacity > 100)
					})
			}) {
				return Err(Error::Invalid);
			}
			if palette.colors.len() > NAMES.len() {
				return Err(Error::Limit);
			}
			for (name, color) in &palette.colors {
				if !NAMES.contains(&name.as_str()) {
					return Err(Error::Invalid);
				}
				parse_color(color)?;
			}
			if let Some(stops) = &palette.backdrop {
				for color in stops {
					parse_color(color)?;
				}
			}
		}
		Ok(())
	}
}

impl Package {
	pub fn validate(&self) -> Result<(), Error> {
		self.manifest.validate()?;
		if self.background_image.len() > MAX_BACKGROUND_BYTES
			|| self.cover_image.len() > MAX_BACKGROUND_BYTES
		{
			return Err(Error::Limit);
		}
		match self.manifest.kind {
			ExtensionKind::Theme if self.wasm.is_empty() => {
				self.theme.as_ref().ok_or(Error::Invalid)?.validate()
			}
			ExtensionKind::Plugin
				if self.theme.is_none()
					&& self.background_image.is_empty()
					&& self.cover_image.is_empty() =>
			{
				if self.wasm.len() > MAX_MODULE_BYTES {
					return Err(Error::Limit);
				}
				runtime::validate_module(&self.wasm)
			}
			_ => Err(Error::Invalid),
		}
	}
}

pub fn parse_package(bytes: &[u8]) -> Result<Package, Error> {
	if bytes.len() > MAX_PACKAGE_BYTES {
		return Err(Error::Limit);
	}
	let mut package: Package = serde_json::from_slice(bytes).map_err(|_| Error::Invalid)?;
	// Creator theme IDs are case-insensitive; storage still uses validated lowercase IDs.
	// Keep plugin identities unchanged, including their action/capability references.
	if package.manifest.kind == ExtensionKind::Theme {
		package.manifest.id.make_ascii_lowercase();
	}
	package.validate()?;
	Ok(package)
}

pub fn parse_catalog(bytes: &[u8]) -> Result<Catalog, Error> {
	if bytes.len() > MAX_CATALOG_BYTES {
		return Err(Error::Limit);
	}
	let mut value: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| Error::Invalid)?;
	// Catalogs cached before the API Proxy plugin became a native setting still list it; drop
	// that entry instead of rejecting every other one. Packages requesting it stay rejected.
	if let Some(entries) = value
		.get_mut("entries")
		.and_then(serde_json::Value::as_array_mut)
	{
		entries.retain(|entry| {
			!entry["manifest"]["capabilities"]
				.as_array()
				.is_some_and(|caps| caps.iter().any(|cap| cap == "api_proxy"))
		});
	}
	let catalog: Catalog = serde_json::from_value(value).map_err(|_| Error::Invalid)?;
	if catalog.api_version != API_VERSION {
		return Err(Error::Version);
	}
	if catalog.entries.len() > 256 {
		return Err(Error::Limit);
	}
	let mut ids = BTreeSet::new();
	for entry in &catalog.entries {
		entry.manifest.validate()?;
		if !entry.manifest.source.is_empty() && !valid_https_url(&entry.manifest.source) {
			return Err(Error::Invalid);
		}
		if entry.description.len() > 1024
			|| entry.description.chars().count() > 256
			|| entry.description.chars().any(char::is_control)
		{
			return Err(Error::Invalid);
		}
		if let Some(preview) = &entry.preview {
			preview.validate()?;
		}
		if !ids.insert(&entry.manifest.id)
			|| !valid_https_url(&entry.release_url)
			|| entry.sha256.len() != 64
			|| !entry.sha256.bytes().all(|b| b.is_ascii_hexdigit())
		{
			return Err(Error::Invalid);
		}
		if entry.download_bytes == 0
			|| entry.download_bytes > MAX_PACKAGE_BYTES as u64
			|| !matches!(entry.source_commit.len(), 40 | 64)
			|| !entry.source_commit.bytes().all(|b| b.is_ascii_hexdigit())
		{
			return Err(Error::Invalid);
		}
	}
	Ok(catalog)
}

impl Invocation {
	pub fn validate(&self, manifest: &Manifest) -> Result<(), Error> {
		let action = manifest
			.actions
			.iter()
			.find(|a| a.id == self.action)
			.ok_or(Error::Invalid)?;
		if let Some(snapshot) = &self.app {
			snapshot.validate(manifest)?;
		}
		if action.surface == Surface::AppEvent {
			if !manifest.capabilities.contains(&Capability::AppEvents)
				|| self.selected_message.is_some()
				|| self.composer.is_some()
				|| !self.values.is_empty()
			{
				return Err(Error::Capability);
			}
			self.app_event.ok_or(Error::Invalid)?.validate(manifest)?;
		} else if self.app_event.is_some() {
			return Err(Error::Capability);
		}
		if let Some(result) = &self.action_result {
			if action.surface != Surface::AppEvent
				|| self.app_event != Some(AppEventKind::Context)
				|| !manifest.capabilities.contains(&Capability::ActionFeedback)
			{
				return Err(Error::Capability);
			}
			result.validate()?;
		}
		if let Some(queries) = &self.queries {
			if !manifest.capabilities.contains(&Capability::DataQueries) {
				return Err(Error::Capability);
			}
			queries.validate()?;
		}
		if let Some(settings) = &self.messaging_settings {
			if !manifest
				.capabilities
				.contains(&Capability::MessagingSettings)
			{
				return Err(Error::Capability);
			}
			settings.validate()?;
		}
		if let Some(folders) = &self.guild_folders {
			if !manifest.capabilities.contains(&Capability::GuildFolders) {
				return Err(Error::Capability);
			}
			folders.validate()?;
		}
		if action.surface == Surface::MessageEvent {
			if !manifest.capabilities.contains(&Capability::MessageEvents)
				|| self.selected_message.is_some()
				|| self.composer.is_some()
				|| !self.values.is_empty()
			{
				return Err(Error::Capability);
			}
			let event = self.message_event.as_ref().ok_or(Error::Invalid)?;
			if event.kind == MessageEventKind::Shown
				&& !manifest
					.capabilities
					.contains(&Capability::MessageAlternatives)
			{
				return Err(Error::Capability);
			}
			event.validate()?;
		} else if self.message_event.is_some() {
			return Err(Error::Capability);
		}
		for (data, capability) in [
			(&self.selected_message, Capability::SelectedMessage),
			(&self.composer, Capability::Composer),
			(&self.storage, Capability::Storage),
		] {
			if let Some(data) = data {
				if !manifest.capabilities.contains(&capability) {
					return Err(Error::Capability);
				}
				if data.len() > MAX_IO_BYTES {
					return Err(Error::Limit);
				}
			}
		}
		// Context-menu actions always name their item, and nothing else receives one.
		match (&self.menu_target, action.surface.is_context_menu()) {
			(Some(target), true) if target.surface() == action.surface => target.validate()?,
			(None, false) => {}
			_ => return Err(Error::Invalid),
		}
		if let Some(reference) = &self.selected_message_ref {
			// The IDs describe the selected text; they never travel without it.
			if self.selected_message.is_none() {
				return Err(Error::Invalid);
			}
			reference.validate()?;
		}
		if self.selected_message.is_some() && action.surface != Surface::Message
			|| self.composer.is_some()
				&& !matches!(action.surface, Surface::Composer | Surface::Draft)
			|| self.tick_ms.is_some() && action.surface != Surface::Tick
			|| self.tick_ms.is_none() && action.surface == Surface::Tick
		{
			return Err(Error::Capability);
		}
		if (self.hook == Some(Hook::Draft)) != (action.surface == Surface::Draft)
			|| action.surface == Surface::Draft && self.composer.is_none()
		{
			return Err(Error::Invalid);
		}
		if action.surface == Surface::Tick
			&& (!self.values.is_empty()
				|| self.message_event.is_some()
				|| self.app.is_some()
				|| self.app_event.is_some()
				|| self.action_result.is_some()
				|| self.queries.is_some()
				|| self.messaging_settings.is_some()
				|| self.guild_folders.is_some())
		{
			return Err(Error::Capability);
		}
		if self.values.len() > MAX_PANEL_ELEMENTS
			|| self
				.values
				.iter()
				.any(|(id, value)| !valid_id(id) || value.len() > 4096)
		{
			return Err(Error::Limit);
		}
		Ok(())
	}
}

impl Output {
	pub fn validate(&self, manifest: &Manifest, input: &Invocation) -> Result<(), Error> {
		let surface = manifest
			.actions
			.iter()
			.find(|action| action.id == input.action)
			.ok_or(Error::Invalid)?
			.surface;
		if let Some(local) = &self.local_message {
			if !manifest.capabilities.contains(&Capability::LocalMessages)
				|| !matches!(
					surface,
					Surface::Composer | Surface::Message | Surface::Panel
				) {
				return Err(Error::Capability);
			}
			if !local.channel_id.is_empty() {
				app::entity_id(&local.channel_id)?;
			}
			if local.content.trim().is_empty() {
				return Err(Error::Invalid);
			}
			if local.content.len() > MAX_LOCAL_MESSAGE_BYTES {
				return Err(Error::Limit);
			}
		}
		if !self.alternatives.is_empty() {
			if !manifest
				.capabilities
				.contains(&Capability::MessageAlternatives)
				|| !matches!(surface, Surface::Message | Surface::MessageEvent)
			{
				return Err(Error::Capability);
			}
			if self.alternatives.len() > MAX_ALTERNATIVES {
				return Err(Error::Limit);
			}
			// The host has a snapshot only for the triggering message. Do not attach a
			// result to a different message whose content may have changed meanwhile.
			let origin = match surface {
				Surface::Message => input
					.selected_message_ref
					.as_ref()
					.map(|r| (&r.channel_id, &r.message_id)),
				Surface::MessageEvent => input
					.message_event
					.as_ref()
					.map(|event| (&event.channel_id, &event.message_id)),
				_ => None,
			};
			for alternative in &self.alternatives {
				app::entity_id(&alternative.channel_id)?;
				app::entity_id(&alternative.message_id)?;
				if origin != Some((&alternative.channel_id, &alternative.message_id)) {
					return Err(Error::Invalid);
				}
				if alternative.text.trim().is_empty()
					|| alternative.text.len() > MAX_ALTERNATIVE_TEXT_BYTES
					|| alternative.note.trim().is_empty()
					|| alternative.note.len() > 128
					|| alternative.note.chars().any(char::is_control)
				{
					return Err(Error::Limit);
				}
			}
		}
		if let Some(status) = &self.composer_status {
			if surface != Surface::Draft
				|| !manifest.capabilities.contains(&Capability::ComposerStatus)
			{
				return Err(Error::Capability);
			}
			if status.len() > 64 || status.chars().any(char::is_control) {
				return Err(Error::Limit);
			}
		}
		if surface == Surface::Draft
			&& (self.replacement.is_some()
				|| self.appearance.is_some()
				|| !self.panel.is_empty()
				|| !self.effects.is_empty()
				|| self.storage.is_some()
				|| self.image_sharing
				|| self.preserve_deleted_messages
				|| !self.background_effects.is_empty()
				|| !self.alternatives.is_empty())
		{
			return Err(Error::Capability);
		}
		if let Some(tweaks) = &self.interface_tweaks {
			if !manifest.capabilities.contains(&Capability::InterfaceTweaks)
				|| !(matches!(surface, Surface::Activation | Surface::Panel)
					|| surface == Surface::Composer && action_toggle(manifest, input))
			{
				return Err(Error::Capability);
			}
			let unique: std::collections::BTreeSet<_> = tweaks.iter().collect();
			if unique.len() != tweaks.len() {
				return Err(Error::Invalid);
			}
		}
		if let Some(interface) = &self.interface_ui {
			if !manifest.capabilities.contains(&Capability::InterfaceUi)
				|| !matches!(
					surface,
					Surface::Activation
						| Surface::Panel
						| Surface::MessageEvent
						| Surface::AppEvent
				) {
				return Err(Error::Capability);
			}
			interface.validate().map_err(|_| Error::Invalid)?;
			if serde_json::to_vec(interface).is_ok_and(|bytes| bytes.len() > MAX_IO_BYTES) {
				return Err(Error::Limit);
			}
		}
		if let Some(start) = &self.start_screen {
			if !manifest.capabilities.contains(&Capability::StartScreen)
				|| !matches!(surface, Surface::Activation | Surface::Panel)
			{
				return Err(Error::Capability);
			}
			if let Some(screen) = start {
				screen.validate().map_err(|_| Error::Invalid)?;
			}
		}
		if surface == Surface::Tick
			&& (self.rich_presence.is_some()
				|| self.image_sharing
				|| self.preserve_deleted_messages
				|| self.replacement.is_some()
				|| !self.panel.is_empty()
				|| self.storage.is_some()
				|| !self.effects.is_empty())
		{
			return Err(Error::Capability);
		}
		if let Some(update) = &self.rich_presence {
			if !manifest.capabilities.contains(&Capability::RichPresence)
				|| !matches!(surface, Surface::Activation | Surface::Panel)
			{
				return Err(Error::Capability);
			}
			if let RichPresenceUpdate::Set { presence } = update {
				presence.validate()?;
			}
		}
		if !self.panel.is_empty() && matches!(surface, Surface::MessageEvent | Surface::AppEvent) {
			return Err(Error::Capability);
		}
		if !self.effects.is_empty() {
			if self.replacement.is_some()
				|| matches!(
					surface,
					Surface::Activation | Surface::MessageEvent | Surface::AppEvent
				) {
				return Err(Error::Capability);
			}
			app::validate_effects(&self.effects, manifest)?;
		}
		if !self.background_effects.is_empty() {
			if !manifest
				.capabilities
				.contains(&Capability::BackgroundEffects)
				|| !matches!(surface, Surface::MessageEvent | Surface::AppEvent)
				|| !self.background_effects.iter().all(
					|effect| matches!(effect, HostEffect::AppAction { action } if action.runs_in_background()),
				) {
				return Err(Error::Capability);
			}
			app::validate_effects(&self.background_effects, manifest)?;
		}
		if let Some(appearance) = &self.appearance {
			if !manifest.capabilities.contains(&Capability::Appearance) {
				return Err(Error::Capability);
			}
			appearance.validate()?;
		}
		if self.image_sharing
			&& (!manifest.capabilities.contains(&Capability::ImageSharing)
				|| !manifest
					.actions
					.iter()
					.any(|a| a.id == input.action && a.surface == Surface::Activation))
		{
			return Err(Error::Capability);
		}
		if self.preserve_deleted_messages
			&& (!manifest.capabilities.contains(&Capability::DeletedMessages)
				|| !manifest
					.actions
					.iter()
					.any(|a| a.id == input.action && a.surface == Surface::Activation))
		{
			return Err(Error::Capability);
		}
		if self.replacement.is_some()
			&& (input.composer.is_none() || !manifest.capabilities.contains(&Capability::Composer))
		{
			return Err(Error::Capability);
		}
		if self.storage.is_some() && !manifest.capabilities.contains(&Capability::Storage) {
			return Err(Error::Capability);
		}
		if self
			.replacement
			.as_ref()
			.is_some_and(|s| s.len() > MAX_IO_BYTES)
			|| self
				.storage
				.as_ref()
				.is_some_and(|s| s.len() > MAX_STORAGE_BYTES)
		{
			return Err(Error::Limit);
		}
		let mut count = 0;
		let mut ids = BTreeSet::new();
		validate_elements(&self.panel, 0, &mut count, &mut ids, manifest)
	}
}

fn action_toggle(manifest: &Manifest, input: &Invocation) -> bool {
	manifest
		.actions
		.iter()
		.any(|action| action.id == input.action && action.toggle)
}

fn validate_elements(
	elements: &[Element],
	depth: usize,
	count: &mut usize,
	ids: &mut BTreeSet<String>,
	manifest: &Manifest,
) -> Result<(), Error> {
	if depth > 8 || elements.len() > MAX_PANEL_ELEMENTS {
		return Err(Error::Limit);
	}
	for element in elements {
		*count += 1;
		if *count > MAX_PANEL_ELEMENTS {
			return Err(Error::Limit);
		}
		let (id, label) = match element {
			Element::ActivityPreview { presence } => {
				presence.validate()?;
				continue;
			}
			Element::Text { text } => {
				if text.len() > 4096 {
					return Err(Error::Limit);
				}
				continue;
			}
			Element::Heading { text } => {
				if text.is_empty() || text.len() > 128 || text.chars().any(char::is_control) {
					return Err(Error::Invalid);
				}
				continue;
			}
			Element::Separator => continue,
			Element::Row { children } => {
				validate_elements(children, depth + 1, count, ids, manifest)?;
				continue;
			}
			Element::Button { id, label } => {
				if !manifest
					.actions
					.iter()
					.any(|a| a.id == *id && a.surface == Surface::Panel)
				{
					return Err(Error::Invalid);
				}
				(id, label)
			}
			Element::TextInput { id, label, value } => {
				if value.len() > 4096 {
					return Err(Error::Limit);
				}
				(id, label)
			}
			Element::Checkbox { id, label, .. } => (id, label),
			Element::Select {
				id,
				label,
				options,
				value,
			} => {
				if options.len() > 32 {
					return Err(Error::Limit);
				}
				let mut unique = BTreeSet::new();
				if options.is_empty()
					|| !options.contains(value)
					|| options.iter().any(|option| {
						option.is_empty()
							|| option.len() > 128
							|| option.chars().any(char::is_control)
							|| !unique.insert(option)
					}) {
					return Err(Error::Invalid);
				}
				(id, label)
			}
			Element::Slider {
				id,
				label,
				min,
				max,
				value,
			} => {
				if min >= max || !(*min..=*max).contains(value) {
					return Err(Error::Invalid);
				}
				(id, label)
			}
		};
		// The reserved interface-row action keeps the SDK's spelling, which `valid_id`
		// rejects; a Button for that exact declared action is accepted.
		let reserved =
			matches!(element, Element::Button { id, .. } if *id == INTERFACE_CLICK_ACTION);
		if (!reserved && !valid_id(id))
			|| !ids.insert(id.clone())
			|| label.is_empty()
			|| label.len() > 128
			|| label.chars().any(char::is_control)
		{
			return Err(Error::Invalid);
		}
	}
	Ok(())
}
