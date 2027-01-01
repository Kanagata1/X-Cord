use crate::voice;
use model::Id;

pub const MAX_SOURCES: usize = 64;
pub const MAX_SOURCE_NAME_BYTES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceId {
	SystemPicker,
	Portal,
	X11Desktop,
	Display(u64),
	Window(u64),
}

impl SourceId {
	pub fn sized_after_pick(self) -> bool {
		matches!(self, Self::Portal)
	}
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
	pub id: SourceId,
	pub name: String,
	pub width: u32,
	pub height: u32,
	pub refresh_hz: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
	Source,
	Preset { width: u32, height: u32 },
}

pub const MAX_SHARE_WIDTH: u32 = 3840;
pub const MAX_SHARE_HEIGHT: u32 = 2160;

const PRESETS: [Resolution; 5] = [
	Resolution::Preset {
		width: 854,
		height: 480,
	},
	Resolution::Preset {
		width: 1280,
		height: 720,
	},
	Resolution::Preset {
		width: 1920,
		height: 1080,
	},
	Resolution::Preset {
		width: 2560,
		height: 1440,
	},
	Resolution::Preset {
		width: 3840,
		height: 2160,
	},
];

pub fn offered_resolutions(
	width: u32,
	height: u32,
	sized_after_pick: bool,
) -> impl Iterator<Item = Resolution> {
	let all = (width > 0 && height > 0) || sized_after_pick;
	let source = all.then_some(Resolution::Source);
	let presets = PRESETS.into_iter().filter(move |preset| {
		all || matches!(preset, Resolution::Preset { height, .. } if *height <= 1080)
	});
	presets.chain(source)
}

const SHARE_RATES: [u32; 3] = [15, 30, 60];
pub fn offered_frame_rates(_refresh_hz: u32) -> impl Iterator<Item = u32> {
	SHARE_RATES.into_iter()
}

pub fn max_share_fps(width: u32, height: u32) -> u32 {
	if width.max(height) <= 1280 && width.min(height) <= 720 { 60 } else { 30 }
}

pub fn picture(
	resolution: Resolution,
	width: u32,
	height: u32,
	sized_after_pick: bool,
) -> Option<(u32, u32)> {
	let bound = match resolution {
		Resolution::Source => (MAX_SHARE_WIDTH, MAX_SHARE_HEIGHT),
		Resolution::Preset { width, height } => (width, height),
	};
	if width > 0 && height > 0 {
		return fit_within(bound, width, height);
	}
	(sized_after_pick || matches!(resolution, Resolution::Preset { height, .. } if height <= 1080))
		.then_some(bound)
}

const MIN_SCALED_EDGE: u32 = 16;

fn fit_within(bound: (u32, u32), width: u32, height: u32) -> Option<(u32, u32)> {
	let (fitted_width, fitted_height) = if width <= bound.0 && height <= bound.1 {
		(width, height)
	} else {
		// The scaled edge rounds to the nearest even pixel.
		let scaled = |edge: u32, to: u32, from: u32| {
			let (edge, to, from) = (u128::from(edge), u128::from(to), u128::from(from));
			u32::try_from((edge * to + from) / (2 * from) * 2)
				.unwrap_or(0)
				.max(MIN_SCALED_EDGE)
		};
		if u64::from(width) * u64::from(bound.1) >= u64::from(height) * u64::from(bound.0) {
			(bound.0, scaled(height, bound.0, width))
		} else {
			(scaled(width, bound.1, height), bound.1)
		}
	};
	let (fitted_width, fitted_height) = (fitted_width & !1, fitted_height & !1);
	(fitted_width >= 2 && fitted_height >= 2).then_some((fitted_width, fitted_height))
}

#[derive(Clone, Debug)]
pub struct AudioApp {
	pub name: String,
	pub id: u64,
}

pub const MAX_AUDIO_APPS: usize = 16;

impl AudioApp {
	pub fn new(pid: u32, instance: u128, name: String) -> Option<Self> {
		use std::hash::{BuildHasher, RandomState};
		static KEY: std::sync::OnceLock<RandomState> = std::sync::OnceLock::new();
		if instance == 0
			|| pid == 0
			|| pid == std::process::id()
			|| name.trim().is_empty()
			|| name.len() > MAX_SOURCE_NAME_BYTES
			|| name.chars().any(char::is_control)
		{
			return None;
		}
		let id = KEY
			.get_or_init(RandomState::new)
			.hash_one((pid, instance, &name));
		(id != 0).then_some(Self {
			name: format!("{name} · {pid}"),
			id,
		})
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AudioFilter {
	#[default]
	Source,
	System,
	Apps([u64; MAX_AUDIO_APPS]),
}

impl AudioFilter {
	pub fn allows(&self, id: u64) -> bool {
		match self {
			Self::Apps(ids) => id != 0 && ids.contains(&id),
			_ => true,
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
	pub source: SourceId,
	pub width: u32,
	pub height: u32,
	pub fps: u32,
	pub cursor: bool,
	pub audio: bool,
	pub audio_filter: AudioFilter,
}
impl Settings {
	pub fn fitted_to(self, width: u32, height: u32) -> Self {
		if width == 0 || height == 0 {
			return self;
		}
		let Some((width, height)) = fit_within((self.width, self.height), width, height) else {
			return self;
		};
		let fitted = Self {
			width,
			height,
			..self
		};
		if fitted.valid() { fitted } else { self }
	}

	pub fn valid(self) -> bool {
		!matches!(self.source, SourceId::Display(0) | SourceId::Window(0))
			&& self.width >= 2
			&& self.height >= 2
			&& self.width <= MAX_SHARE_WIDTH
			&& self.height <= MAX_SHARE_HEIGHT
			&& self.width.is_multiple_of(2)
			&& self.height.is_multiple_of(2)
			&& SHARE_RATES.contains(&self.fps)
			&& self.fps <= max_share_fps(self.width,self.height)
	}

	pub fn bit_rate(self) -> u32 {
		let pixels = u64::from(self.width) * u64::from(self.height);
		let base = if pixels <= 854 * 480 {
			2_000_000
		} else if pixels <= 1280 * 720 {
			4_000_000
		} else if pixels <= 1920 * 1080 {
			8_000_000
		} else if pixels >= 3840 * 2160 {
			16_000_000
		} else {
			let scaled = 8_000_000u64 * pixels / (1920 * 1080);
			u32::try_from(scaled.min(12_000_000)).unwrap_or(12_000_000)
		};
		let scale = if self.fps == 60 { 2 } else { 1 };
		base.saturating_mul(scale).min(16_000_000)
	}
}

#[derive(Debug)]
pub enum Event {
	Created {
		rtc_server: Id,
		rtc_channel: Id,
	},
	Server {
		token: Option<voice::Secret>,
		endpoint: Option<String>,
	},
	Deleted {
		reason: Option<&'static str>,
	},
	Failed(&'static str),
	Viewers(u16),
}
impl Event {
	pub(crate) fn bytes(&self) -> usize {
		match self {
			Self::Server { token, endpoint } => {
				token.as_ref().map_or(0, voice::Secret::bytes)
					+ endpoint.as_ref().map_or(0, String::capacity)
			}
			_ => 0,
		}
	}
}

#[cfg(test)]
mod audio_tests {
	#[test]
	fn share_rate_limit() {
		for hz in [0,60,144,240] {
			assert_eq!(super::offered_frame_rates(hz).collect::<Vec<_>>(), [15,30,60]);
		}
		let mut config = super::Settings {
			source: super::SourceId::Display(1), width: 1920, height: 1080,
			fps: 30, cursor: true, audio: false, audio_filter: super::AudioFilter::Source,
		};
		for fps in [0,15,30,60,61,90,120] {
			config.fps = fps;
			assert_eq!(config.valid(),matches!(fps,15 | 30));
		}
		config.width=1280;
		config.height=720;
		config.fps=60;
		assert!(config.valid());
	}

	use super::{AudioApp, AudioFilter, MAX_AUDIO_APPS};

	#[test]
	fn app_grants_do_not_follow_reused_process_ids_or_new_apps() {
		let pid = std::process::id().wrapping_add(1);
		let app = AudioApp::new(pid, 42, "game".into()).unwrap();
		let mut ids = [0; MAX_AUDIO_APPS];
		ids[0] = app.id;
		let filter = AudioFilter::Apps(ids);
		assert!(filter.allows(AudioApp::new(pid, 42, "game".into()).unwrap().id));
		assert!(!filter.allows(AudioApp::new(pid, 42, "call".into()).unwrap().id));
		assert!(!filter.allows(AudioApp::new(pid + 1, 42, "game".into()).unwrap().id));
		assert!(!filter.allows(AudioApp::new(pid, 43, "game".into()).unwrap().id));
		assert!(AudioApp::new(pid, 0, "game".into()).is_none());
		assert!(!filter.allows(0));
		assert!(AudioApp::new(std::process::id(), 42, "self".into()).is_none());
	}
}
