
use serde::{Deserialize, Serialize};

pub const MAX_START_TITLE_BYTES: usize = 64;
pub const MAX_START_SUBTITLE_BYTES: usize = 128;
pub const MAX_START_IMAGES: usize = 4;
pub const MAX_START_IMAGE_CELLS: u16 = 160;
pub const MAX_START_FRAMES: usize = 120;
pub const MAX_START_FPS: u8 = 30;
pub const MAX_START_PALETTE: usize = 3;
pub const MAX_START_CELL_PIXELS: u8 = 8;
pub const MAX_START_FRAME_BYTES: usize = 160 * 1024;
pub const MIN_START_WINDOW_SIDE: u16 = 240;
pub const MAX_START_WINDOW_WIDTH: u16 = 1600;
pub const MAX_START_WINDOW_HEIGHT: u16 = 1200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartImage {
	pub width: u16,
	pub height: u16,
	pub palette: Vec<String>,
	pub frames: Vec<String>,
	#[serde(default = "default_fps")]
	pub fps: u8,
	#[serde(default = "default_cell")]
	pub cell: u8,
}

fn default_fps() -> u8 {
	12
}

fn default_cell() -> u8 {
	3
}

impl StartImage {
	pub fn frame_bytes(&self) -> usize {
		(usize::from(self.width) * usize::from(self.height)).div_ceil(4)
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartWindow {
	pub width: u16,
	pub height: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartScreen {
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub images: Vec<StartImage>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub title: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub subtitle: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub window: Option<StartWindow>,
}

fn color(value: &str) -> bool {
	let hex = |text: &str| text.bytes().all(|b| b.is_ascii_hexdigit());
	if let Some(rest) = value.strip_prefix("accent") {
		return rest.is_empty()
			|| rest
				.strip_prefix(':')
				.is_some_and(|a| a.len() == 2 && hex(a));
	}
	matches!(value.len(), 7 | 9) && value.starts_with('#') && hex(&value[1..])
}

fn text(value: &Option<String>, limit: usize) -> bool {
	value.as_ref().is_none_or(|text| {
		!text.is_empty() && text.len() <= limit && !text.chars().any(char::is_control)
	})
}

fn base64_len(value: &str) -> Option<usize> {
	let bytes = value.as_bytes();
	if !bytes.len().is_multiple_of(4) {
		return None;
	}
	let padding = bytes.iter().rev().take_while(|b| **b == b'=').count();
	if padding > 2 {
		return None;
	}
	let body = &bytes[..bytes.len() - padding];
	if !body
		.iter()
		.all(|b| b.is_ascii_alphanumeric() || *b == b'+' || *b == b'/')
	{
		return None;
	}
	Some(bytes.len() / 4 * 3 - padding)
}

impl StartScreen {
	pub fn validate(&self) -> Result<(), &'static str> {
		if !text(&self.title, MAX_START_TITLE_BYTES) {
			return Err("start screen title must be 1 through 64 bytes without controls");
		}
		if !text(&self.subtitle, MAX_START_SUBTITLE_BYTES) {
			return Err("start screen subtitle must be 1 through 128 bytes without controls");
		}
		if self.window.is_some_and(|window| {
			!(MIN_START_WINDOW_SIDE..=MAX_START_WINDOW_WIDTH).contains(&window.width)
				|| !(MIN_START_WINDOW_SIDE..=MAX_START_WINDOW_HEIGHT).contains(&window.height)
		}) {
			return Err("start screen window must be 240 through 1600 by 240 through 1200");
		}
		if self.images.len() > MAX_START_IMAGES {
			return Err("start screen allows at most 4 images");
		}
		let mut total = 0usize;
		for image in &self.images {
			if !(1..=MAX_START_IMAGE_CELLS).contains(&image.width)
				|| !(1..=MAX_START_IMAGE_CELLS).contains(&image.height)
			{
				return Err("start screen image must be 1 through 160 cells per side");
			}
			if image.palette.is_empty()
				|| image.palette.len() > MAX_START_PALETTE
				|| !image.palette.iter().all(|value| color(value))
			{
				return Err(
					"start screen image palette needs 1 through 3 colors or accent entries",
				);
			}
			if image.frames.is_empty() || image.frames.len() > MAX_START_FRAMES {
				return Err("start screen image needs 1 through 120 frames");
			}
			if image.frames.len() > 1 && !(1..=MAX_START_FPS).contains(&image.fps) {
				return Err("start screen animation fps must be 1 through 30");
			}
			if !(1..=MAX_START_CELL_PIXELS).contains(&image.cell) {
				return Err("start screen image cell must be 1 through 8 pixels");
			}
			let expected = image.frame_bytes();
			for frame in &image.frames {
				if base64_len(frame) != Some(expected) {
					return Err("start screen frame must be base64 of exactly the packed cells");
				}
				total += expected;
			}
		}
		if total > MAX_START_FRAME_BYTES {
			return Err("start screen frames exceed 160 KiB");
		}
		Ok(())
	}
}

pub(crate) fn present<'de, D>(deserializer: D) -> Result<Option<Option<StartScreen>>, D::Error>
where
	D: serde::Deserializer<'de>,
{
	Option::<StartScreen>::deserialize(deserializer).map(Some)
}
