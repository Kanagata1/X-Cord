use serde::{Deserialize, Serialize};

pub const MAX_ALTERNATIVE_TEXT_BYTES: usize = 8 * 1024;
pub const MAX_ALTERNATIVES: usize = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageAlternative {
	pub channel_id: String,
	pub message_id: String,
	pub text: String,
	pub note: String,
	#[serde(default)]
	pub show: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageAlternativesOutput<T = crate::Output> {
	#[serde(flatten)]
	pub output: T,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub alternatives: Vec<MessageAlternative>,
}
