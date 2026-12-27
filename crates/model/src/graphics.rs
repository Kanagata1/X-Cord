
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GpuPreference {
	#[default]
	Automatic,
	HighPerformance,
	PowerSaving,
}
impl GpuPreference {
	pub const ALL: [Self; 3] = [Self::Automatic, Self::HighPerformance, Self::PowerSaving];
	pub fn label(self) -> &'static str {
		match self {
			Self::Automatic => "Automatic",
			Self::HighPerformance => "High performance",
			Self::PowerSaving => "Power saving",
		}
	}
	pub fn description(self) -> &'static str {
		match self {
			Self::Automatic => "Let X-Cord choose the GPU that can draw this window.",
			Self::HighPerformance => "Use the discrete graphics card when one is available.",
			Self::PowerSaving => "Use integrated graphics to save battery.",
		}
	}
	fn key(self) -> &'static str {
		match self {
			Self::Automatic => "automatic",
			Self::HighPerformance => "high-performance",
			Self::PowerSaving => "power-saving",
		}
	}
}
impl From<String> for GpuPreference {
	fn from(value: String) -> Self {
		Self::ALL
			.into_iter()
			.find(|candidate| candidate.key() == value)
			.unwrap_or_default()
	}
}
impl From<GpuPreference> for String {
	fn from(value: GpuPreference) -> Self {
		value.key().to_owned()
	}
}
impl serde::Serialize for GpuPreference {
	fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
		serializer.serialize_str(self.key())
	}
}
impl<'de> serde::Deserialize<'de> for GpuPreference {
	fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
		// Tolerate a value written by a newer build rather than rejecting every preference.
		Ok(Self::from(String::deserialize(deserializer)?))
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GraphicsApi {
	Vulkan,
	#[serde(rename = "directx12")]
	DirectX12,
	Metal,
	OpenGl,
	#[default]
	#[serde(other)]
	Automatic,
}
impl GraphicsApi {
	pub const ALL: [Self; 5] = [
		Self::Automatic,
		Self::Vulkan,
		Self::DirectX12,
		Self::Metal,
		Self::OpenGl,
	];
	pub fn label(self) -> &'static str {
		match self {
			Self::Automatic => "Automatic",
			Self::Vulkan => "Vulkan",
			Self::DirectX12 => "DirectX 12",
			Self::Metal => "Metal",
			Self::OpenGl => "OpenGL",
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn round_trips_through_storage_keys() {
		{
			for preference in GpuPreference::ALL {
				let key = String::from(preference);
				assert_eq!(GpuPreference::from(key), preference);
			}
		}
		{
			assert_eq!(GpuPreference::default(), GpuPreference::Automatic);
			assert_eq!(
				GpuPreference::from("quantum-gpu".to_owned()),
				GpuPreference::Automatic
			);
			assert_eq!(GpuPreference::from(String::new()), GpuPreference::Automatic);
		}
	}
}
