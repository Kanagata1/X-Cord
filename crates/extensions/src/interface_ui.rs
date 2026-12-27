
use serde::{Deserialize, Serialize};

pub const MAX_INTERFACE_NODES: usize = 512;
pub const MAX_INTERFACE_TEXT_BYTES: usize = 256;
pub const MAX_INTERFACE_BADGE_BYTES: usize = 32;
pub const MAX_INTERFACE_ID_BYTES: usize = 64;
pub const MAX_INTERFACE_INDENT: u8 = 8;
pub const MAX_INTERFACE_DOCK_ITEMS: usize = 64;

pub const INTERFACE_CLICK_ACTION: &str = "interface_click";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceIcon {
	Speaker,
	MicrophoneSlash,
	HeadphonesSlash,
	ChevronDown,
	ChevronRight,
	Server,
	Hash,
	Gear,
	HangUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceTint {
	Positive,
	Danger,
	Muted,
}

pub(crate) fn is_false(value: &bool) -> bool {
	!value
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterfaceNode {
	#[serde(default)]
	pub id: String,
	#[serde(default)]
	pub indent: u8,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub icon: Option<InterfaceIcon>,
	pub text: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub badge: Option<String>,
	#[serde(default, skip_serializing_if = "is_false")]
	pub emphasis: bool,
	#[serde(default, skip_serializing_if = "is_false")]
	pub selected: bool,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub tint: Option<InterfaceTint>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub native: Option<InterfaceNative>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InterfaceNative {
	JoinVoice { channel_id: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterfaceSize {
	pub width: u16,
	pub height: u16,
}

pub const MIN_INTERFACE_WINDOW_SIDE: u16 = 200;
pub const MAX_INTERFACE_WINDOW_WIDTH: u16 = 1600;
pub const MAX_INTERFACE_WINDOW_HEIGHT: u16 = 1200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InterfaceWindow {
	Call,
	Chat { channel_id: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterfaceDockItem {
	pub id: String,
	pub label: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub guild_id: Option<String>,
	#[serde(default, skip_serializing_if = "is_false")]
	pub selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceControl {
	Disconnect,
	Mute,
	Deafen,
	Friends,
	Messages,
	Settings,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterfaceUi {
	pub nodes: Vec<InterfaceNode>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub window: Option<InterfaceWindow>,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub dock: Vec<InterfaceDockItem>,
	#[serde(default, skip_serializing_if = "is_false")]
	pub add_server: bool,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub controls: Vec<InterfaceControl>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub size: Option<InterfaceSize>,
}

fn snowflake(id: &str) -> bool {
	(1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

fn printable(value: &str) -> bool {
	!value.chars().any(char::is_control) && !value.trim().is_empty()
}

impl InterfaceUi {
	pub fn validate(&self) -> Result<(), &'static str> {
		if self.nodes.len() > MAX_INTERFACE_NODES {
			return Err("interface tree exceeds 512 rows");
		}
		let mut ids = std::collections::BTreeSet::new();
		for node in &self.nodes {
			if node.id.len() > MAX_INTERFACE_ID_BYTES {
				return Err("interface row id exceeds 64 bytes");
			}
			if !node.id.is_empty() && !ids.insert(node.id.as_str()) {
				return Err("interface row ids must be unique");
			}
			if node.text.len() > MAX_INTERFACE_TEXT_BYTES {
				return Err("interface row text exceeds 256 bytes");
			}
			if node.text.is_empty() {
				return Err("interface row text must not be empty");
			}
			if !printable(&node.text) {
				return Err("interface row text must be printable and not blank");
			}
			if node.badge.as_ref().is_some_and(|badge| {
				badge.len() > MAX_INTERFACE_BADGE_BYTES || badge.is_empty() || !printable(badge)
			}) {
				return Err("interface row badge must be 1 through 32 printable bytes");
			}
			if node.indent > MAX_INTERFACE_INDENT {
				return Err("interface row indent exceeds 8");
			}
			if let Some(InterfaceNative::JoinVoice { channel_id }) = &node.native
				&& !snowflake(channel_id)
			{
				return Err("interface native join needs a snowflake channel id");
			}
		}
		for (index, control) in self.controls.iter().enumerate() {
			if self.controls[..index].contains(control) {
				return Err("interface controls must not repeat");
			}
		}
		if self.size.is_some_and(|size| {
			!(MIN_INTERFACE_WINDOW_SIDE..=MAX_INTERFACE_WINDOW_WIDTH).contains(&size.width)
				|| !(MIN_INTERFACE_WINDOW_SIDE..=MAX_INTERFACE_WINDOW_HEIGHT).contains(&size.height)
		}) {
			return Err("interface window size must be 200 through 1600 by 200 through 1200");
		}
		if self.dock.len() > MAX_INTERFACE_DOCK_ITEMS {
			return Err("interface dock exceeds 64 items");
		}
		for item in &self.dock {
			if item.id.is_empty() || item.id.len() > MAX_INTERFACE_ID_BYTES {
				return Err("interface dock id must be 1 through 64 bytes");
			}
			if !ids.insert(item.id.as_str()) {
				return Err("interface row ids must be unique");
			}
			if item.label.is_empty()
				|| item.label.len() > MAX_INTERFACE_TEXT_BYTES
				|| !printable(&item.label)
			{
				return Err("interface dock label must be 1 through 256 printable bytes");
			}
			if item.guild_id.as_deref().is_some_and(|id| !snowflake(id)) {
				return Err("interface dock guild id must be a snowflake");
			}
		}
		if let Some(InterfaceWindow::Chat { channel_id }) = &self.window
			&& !snowflake(channel_id)
		{
			return Err("interface chat window needs a snowflake channel id");
		}
		Ok(())
	}
}
