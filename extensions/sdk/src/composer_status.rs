use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hook {
	Draft,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct HookInvocation<T = crate::Invocation> {
	#[serde(flatten)]
	pub invocation: T,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub hook: Option<Hook>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComposerStatusOutput {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub composer_status: Option<String>,
}
