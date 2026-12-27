use crate::AppInvocation;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectedMessageRef {
	pub channel_id: String,
	pub message_id: String,
	pub author_id: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub guild_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageActionInvocation {
	#[serde(flatten)]
	pub invocation: AppInvocation,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub selected_message_ref: Option<SelectedMessageRef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuInvocation {
	#[serde(flatten)]
	pub invocation: AppInvocation,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub menu_target: Option<MenuTarget>,
}
