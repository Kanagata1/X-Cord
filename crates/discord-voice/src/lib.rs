mod activity;
pub mod audio;
pub mod camera;
mod capture;
mod crypto;
mod diagnostics;
mod jitter;
mod limiter;
mod microphone;
mod mixer;
mod presentation;
pub mod screen;
mod stream_audio_receive;
mod stream_playout;
mod stream_sync;
mod teardown;
mod timer;
pub mod soundpad;
mod transport;
mod transport_feedback;
mod video;
mod video_av1;
mod video_codec;
// Linux has no shared hardware encoder, but the camera's GStreamer encoder still takes the
// same configuration, so the facade is compiled on every supported platform.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
mod video_encode;
mod video_feedback;
mod video_hevc;
mod video_playout;
mod video_receive;
mod video_sps;
pub use crypto::Identity;
pub use teardown::wait_for_media_threads;
pub use transport::{DISCONNECTED_BY_DISCORD, run, run_stream, run_with_identity, watch_stream};
pub use video_receive::{RemoteFrame, VideoSink};
pub mod camera_video;

pub use presentation::{PlaybackFrame, Presentation};

pub type Frame = [f32; 960];
#[derive(Clone, Copy)]
pub struct Controls {
	pub muted: bool,
	pub activity_threshold_db: i16,
	pub push_to_talk: bool,
	pub camera: u64,
	pub camera_rate: model::voice_settings::CameraFrameRate,
	pub deafened: bool,
	pub user_volumes: [(u64, u16); 64],
	pub stream_gains: [Option<(u64, u16)>; client_core::voice::MAX_WATCHED_STREAMS],
	pub output_volume: u16,
	pub microphone: model::voice_settings::MicrophoneQuality,
	pub channel_bitrate: Option<u32>,
}
impl Default for Controls {
	fn default() -> Self {
		Self {
			muted: false,
			activity_threshold_db: -45,
			push_to_talk: false,
			camera: 0,
			camera_rate: model::voice_settings::CameraFrameRate::default(),
			deafened: false,
			user_volumes: [(0, 100); 64],
			stream_gains: [None; client_core::voice::MAX_WATCHED_STREAMS],
			output_volume: 100,
			microphone: Default::default(),
			channel_bitrate: None,
		}
	}
}
pub enum Status {
	Connecting,
	Discovering,
	TransportReady,
	CameraAvailable(bool),
	Securing,
	WaitingForPeer,
	Ready {
		privacy_code: Option<String>,
	},
	RemoteAudio,
	Latency(Option<std::time::Duration>),
	Speaking(Box<[u64; 64]>),
}

#[cfg(test)]
mod test_mls;

// Exercise the exact vendored SHAKE adapter, without enabling unused HPKE backends.
#[cfg(test)]
#[path = "../../../vendor/hpke-rs/src/serein_sha3.rs"]
mod hpke_sha3;
