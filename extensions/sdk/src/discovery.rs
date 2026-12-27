use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostInfo {
	pub api_version: u32,
	pub sdk_revision: u32,
	pub capabilities: Vec<String>,
	pub app_events: Vec<String>,
	#[serde(default)]
	pub interface_tweaks: Vec<String>,
}
impl HostInfo {
	pub fn supports(&self, capability: &str) -> bool {
		self.capabilities.iter().any(|name| name == capability)
	}
	pub fn supports_event(&self, event: &str) -> bool {
		self.app_events.iter().any(|name| name == event)
	}
	pub fn supports_tweak(&self, tweak: &str) -> bool {
		self.interface_tweaks.iter().any(|name| name == tweak)
	}
}
