
#[cfg(target_os = "macos")]
#[path = "video_encode_macos.rs"]
pub(crate) mod macos;
#[cfg(target_os = "windows")]
#[path = "video_encode_windows.rs"]
pub(crate) mod windows;

#[cfg(target_os = "macos")]
pub(crate) use macos as hardware;
#[cfg(target_os = "windows")]
pub(crate) use windows as hardware;

#[derive(Clone, Copy)]
pub(crate) struct Config {
	pub width: u32,
	pub height: u32,
	pub fps: u32,
	pub bit_rate: u32,
	pub max_bytes: usize,
	pub profile: Profile,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Profile {
	Baseline,
	#[cfg_attr(target_os = "linux", allow(dead_code))]
	Main,
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceFormat {
	Bgra,
	Rgb,
}

#[cfg(target_os = "macos")]
impl SourceFormat {
	pub(crate) fn bytes_per_pixel(self) -> usize {
		match self {
			Self::Bgra => 4,
			Self::Rgb => 3,
		}
	}
}
