use serde::{Deserialize, Serialize};

pub const MAX_LOCAL_MESSAGE_BYTES: usize = 8 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalMessage {
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub channel_id: String,
	pub content: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalMessageOutput<T = crate::Output> {
	#[serde(flatten)]
	pub output: T,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub local_message: Option<LocalMessage>,
}
