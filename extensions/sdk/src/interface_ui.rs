
use serde::{Deserialize, Serialize};

pub const MAX_INTERFACE_NODES: usize = 512;
pub const MAX_INTERFACE_TEXT_BYTES: usize = 256;
pub const INTERFACE_CLICK_ACTION: &str = "interface_click";
pub const MAX_INTERFACE_BADGE_BYTES: usize = 32;
pub const MAX_INTERFACE_ID_BYTES: usize = 64;
pub const MAX_INTERFACE_INDENT: u8 = 8;
pub const MAX_INTERFACE_DOCK_ITEMS: usize = 64;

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

fn is_false(value: &bool) -> bool {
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterfaceUiOutput {
	#[serde(flatten)]
	pub output: crate::Output,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub interface_ui: Option<InterfaceUi>,
}

#[cfg(test)]
mod tests {
	use super::*;

	fn node(id: &str, text: &str) -> InterfaceNode {
		InterfaceNode {
			id: id.into(),
			indent: 0,
			icon: None,
			text: text.into(),
			badge: None,
			emphasis: false,
			selected: false,
			tint: None,
			native: None,
		}
	}

	fn dock(id: &str, label: &str, guild_id: Option<&str>) -> InterfaceDockItem {
		InterfaceDockItem {
			id: id.into(),
			label: label.into(),
			guild_id: guild_id.map(str::to_owned),
			selected: false,
		}
	}

	#[test]
	fn bounds_and_unique_ids_are_enforced() {
		let mut ui = InterfaceUi {
			nodes: vec![node("a", "one"), node("a", "two")],
			window: None,
			dock: Vec::new(),
			add_server: false,
			controls: Vec::new(),
			size: None,
		};
		assert!(ui.validate().is_err(), "duplicate ids rejected");
		ui.nodes[1].id = "b".into();
		assert!(ui.validate().is_ok());
		ui.nodes[1].text = "x".repeat(MAX_INTERFACE_TEXT_BYTES + 1);
		assert!(ui.validate().is_err(), "oversized text rejected");
		ui.nodes[1].text = "ok".into();
		ui.nodes[1].indent = MAX_INTERFACE_INDENT + 1;
		assert!(ui.validate().is_err(), "oversized indent rejected");
		ui.nodes[1].indent = 2;
		for (label, text) in [
			("control character in row text", "bad\u{7}text"),
			("whitespace-only row text", "  \t "),
			("newline in row text", "two\nlines"),
		] {
			ui.nodes[1].text = text.into();
			assert!(ui.validate().is_err(), "{label} rejected");
		}
		ui.nodes[1].text = "ok".into();
		ui.nodes[1].badge = Some("count".into());
		assert!(ui.validate().is_ok(), "plain badge accepted");
		ui.nodes[1].badge = Some("  ".into());
		assert!(ui.validate().is_err(), "whitespace-only badge rejected");
		ui.nodes[1].badge = Some("b\u{1b}".into());
		assert!(
			ui.validate().is_err(),
			"control character in badge rejected"
		);
		ui.nodes[1].badge = None;
		ui.nodes
			.extend((0..MAX_INTERFACE_NODES).map(|i| node(&format!("n{i}"), "row")));
		assert!(ui.validate().is_err(), "oversized tree rejected");
		ui.nodes.truncate(2);
		ui.window = Some(InterfaceWindow::Chat {
			channel_id: "../x".into(),
		});
		assert!(ui.validate().is_err(), "non-snowflake chat id rejected");
		ui.window = Some(InterfaceWindow::Chat {
			channel_id: "20".into(),
		});
		assert!(ui.validate().is_ok());
		ui.dock = vec![dock("dock:a", "Alpha", Some("10"))];
		assert!(ui.validate().is_ok(), "valid dock item accepted");
		ui.dock.push(dock("", "Empty", None));
		assert!(ui.validate().is_err(), "empty dock id rejected");
		ui.dock[1].id = "a".into();
		assert!(
			ui.validate().is_err(),
			"dock id duplicating a row id rejected"
		);
		ui.dock[1].id = "dock:b".into();
		ui.dock.push(dock("dock:b", "Duplicate", None));
		assert!(ui.validate().is_err(), "duplicate dock id rejected");
		ui.dock.pop();
		ui.dock[1].label = String::new();
		assert!(ui.validate().is_err(), "empty dock label rejected");
		ui.dock[1].label = "\u{0}badge".into();
		assert!(
			ui.validate().is_err(),
			"control character in dock label rejected"
		);
		ui.dock[1].label = "   ".into();
		assert!(
			ui.validate().is_err(),
			"whitespace-only dock label rejected"
		);
		ui.dock[1].label = "Beta".into();
		ui.dock[1].guild_id = Some("../guild".into());
		assert!(
			ui.validate().is_err(),
			"non-snowflake dock guild id rejected"
		);
		ui.dock[1].guild_id = None;
		assert!(ui.validate().is_ok());
		ui.dock
			.extend((0..MAX_INTERFACE_DOCK_ITEMS).map(|i| dock(&format!("dock:{i}"), "Row", None)));
		assert!(ui.validate().is_err(), "oversized dock rejected");
		ui.dock.clear();
		assert!(ui.validate().is_ok());
		ui.controls = vec![
			InterfaceControl::Mute,
			InterfaceControl::Settings,
			InterfaceControl::Mute,
		];
		assert!(ui.validate().is_err(), "repeated control rejected");
		ui.controls.pop();
		assert!(ui.validate().is_ok(), "distinct controls accepted");
		ui.nodes[1].native = Some(InterfaceNative::JoinVoice {
			channel_id: "../x".into(),
		});
		assert!(ui.validate().is_err(), "non-snowflake native join rejected");
		ui.nodes[1].native = Some(InterfaceNative::JoinVoice {
			channel_id: "30".into(),
		});
		assert!(ui.validate().is_ok(), "native join accepted");
		for (width, height, ok) in [
			(MIN_INTERFACE_WINDOW_SIDE, MIN_INTERFACE_WINDOW_SIDE, true),
			(
				MAX_INTERFACE_WINDOW_WIDTH,
				MAX_INTERFACE_WINDOW_HEIGHT,
				true,
			),
			(MIN_INTERFACE_WINDOW_SIDE - 1, 600, false),
			(800, MIN_INTERFACE_WINDOW_SIDE - 1, false),
			(MAX_INTERFACE_WINDOW_WIDTH + 1, 600, false),
			(800, MAX_INTERFACE_WINDOW_HEIGHT + 1, false),
		] {
			ui.size = Some(InterfaceSize { width, height });
			assert_eq!(ui.validate().is_ok(), ok, "size {width}x{height}");
		}
	}

	#[test]
	fn wire_shape_is_snake_case_and_optional_fields_absent() {
		let ui = InterfaceUi {
			nodes: vec![InterfaceNode {
				icon: Some(InterfaceIcon::MicrophoneSlash),
				tint: Some(InterfaceTint::Danger),
				badge: Some("You".into()),
				native: Some(InterfaceNative::JoinVoice {
					channel_id: "30".into(),
				}),
				..node("channel:1", "Lobby")
			}],
			window: Some(InterfaceWindow::Chat {
				channel_id: "20".into(),
			}),
			dock: vec![dock("dock:1", "Voice club", Some("10"))],
			add_server: true,
			controls: vec![
				InterfaceControl::Disconnect,
				InterfaceControl::Mute,
				InterfaceControl::Deafen,
				InterfaceControl::Friends,
				InterfaceControl::Messages,
				InterfaceControl::Settings,
			],
			size: Some(InterfaceSize {
				width: 360,
				height: 640,
			}),
		};
		let json = serde_json::to_value(&ui).unwrap();
		assert_eq!(json["nodes"][0]["icon"], "microphone_slash");
		assert_eq!(json["nodes"][0]["tint"], "danger");
		assert_eq!(json["window"]["kind"], "chat");
		assert_eq!(json["window"]["channel_id"], "20");
		assert_eq!(json["dock"][0]["id"], "dock:1");
		assert_eq!(json["dock"][0]["guild_id"], "10");
		assert!(json["dock"][0].get("selected").is_none());
		assert_eq!(json["add_server"], true);
		assert_eq!(
			json["nodes"][0]["native"],
			serde_json::json!({"type": "join_voice", "channel_id": "30"})
		);
		assert_eq!(
			json["size"],
			serde_json::json!({"width": 360, "height": 640})
		);
		assert_eq!(
			json["controls"],
			serde_json::json!([
				"disconnect",
				"mute",
				"deafen",
				"friends",
				"messages",
				"settings"
			])
		);
		let call = serde_json::to_value(InterfaceWindow::Call).unwrap();
		assert_eq!(call, serde_json::json!({"kind": "call"}));
		let plain = serde_json::to_value(InterfaceUi::default()).unwrap();
		assert!(plain.get("window").is_none());
		assert!(plain.get("dock").is_none());
		assert!(plain.get("add_server").is_none());
		assert!(plain.get("controls").is_none());
		assert!(plain.get("size").is_none());
		let listed: InterfaceUi =
			serde_json::from_value(serde_json::json!({"nodes": [], "controls": ["mute"]})).unwrap();
		assert_eq!(listed.controls, [InterfaceControl::Mute]);
		let plain_node = serde_json::to_value(node("", "row")).unwrap();
		assert!(plain_node.get("icon").is_none());
		assert!(plain_node.get("badge").is_none());
		assert!(plain_node.get("emphasis").is_none());
		assert!(plain_node.get("native").is_none());
		assert_eq!(plain_node["id"], "");
		let wrapper = InterfaceUiOutput {
			interface_ui: Some(ui),
			..Default::default()
		};
		let json = serde_json::to_value(&wrapper).unwrap();
		assert!(json.get("interface_ui").is_some());
		assert!(json.get("panel").is_some(), "Output fields stay flattened");
	}
}
