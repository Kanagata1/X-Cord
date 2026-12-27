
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartScreenOutput {
	#[serde(flatten)]
	pub output: crate::Output,
	#[serde(
		default,
		skip_serializing_if = "Option::is_none",
		deserialize_with = "present"
	)]
	pub start_screen: Option<Option<StartScreen>>,
}

fn present<'de, D>(deserializer: D) -> Result<Option<Option<StartScreen>>, D::Error>
where
	D: serde::Deserializer<'de>,
{
	Option::<StartScreen>::deserialize(deserializer).map(Some)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn screen() -> StartScreen {
		StartScreen {
			images: vec![StartImage {
				width: 2,
				height: 2,
				palette: vec!["#33aa55".into(), "#ffffff80".into()],
				frames: vec!["bA==".into(), "AA==".into()],
				fps: 12,
				cell: 3,
			}],
			title: Some("Loading".into()),
			subtitle: None,
			window: Some(StartWindow {
				width: 360,
				height: 480,
			}),
		}
	}

	fn zeros(bytes: usize) -> String {
		let mut text = "AAAA".repeat(bytes / 3);
		text.push_str(["", "AA==", "AAA="][bytes % 3]);
		text
	}

	#[test]
	fn bounds_are_enforced() {
		assert_eq!(screen().validate(), Ok(()));
		let rejected = |why: &str, change: fn(&mut StartScreen)| {
			let mut screen = screen();
			change(&mut screen);
			assert!(screen.validate().is_err(), "{why}");
		};
		rejected("unpadded base64", |s| s.images[0].frames[0] = "bA".into());
		rejected("a symbol outside base64", |s| {
			s.images[0].frames[0] = "b-==".into()
		});
		rejected("frames shorter than the size", |s| s.images[0].height = 3);
		rejected("too many frames", |s| {
			s.images[0].frames = vec!["AA==".into(); MAX_START_FRAMES + 1]
		});
		rejected("too many images", |s| {
			s.images = vec![s.images[0].clone(); MAX_START_IMAGES + 1]
		});
		rejected("a color missing a digit", |s| {
			s.images[0].palette[1] = "#ffffff8".into()
		});
		rejected("a color that is not hex", |s| {
			s.images[0].palette[0] = "#33aa5g".into()
		});
		rejected("an accent with a bad opacity", |s| {
			s.images[0].palette[1] = "accent:8".into()
		});
		rejected("a misspelled accent", |s| {
			s.images[0].palette[0] = "accents".into()
		});
		let mut accented = screen();
		accented.images[0].palette = vec!["accent".into(), "accent:2E".into()];
		assert!(accented.validate().is_ok(), "accent entries are valid");
		rejected("an animation at 0 fps", |s| s.images[0].fps = 0);
		rejected("a window under 240 wide", |s| {
			s.window = Some(StartWindow {
				width: MIN_START_WINDOW_SIDE - 1,
				height: 480,
			})
		});
		rejected("a window over 1200 tall", |s| {
			s.window = Some(StartWindow {
				width: 360,
				height: MAX_START_WINDOW_HEIGHT + 1,
			})
		});
		let mut bounds = screen();
		for (width, height) in [
			(MIN_START_WINDOW_SIDE, MAX_START_WINDOW_HEIGHT),
			(MAX_START_WINDOW_WIDTH, MIN_START_WINDOW_SIDE),
		] {
			bounds.window = Some(StartWindow { width, height });
			assert_eq!(bounds.validate(), Ok(()), "{width}×{height} is allowed");
		}
		let mut still = screen();
		still.images[0].frames.truncate(1);
		still.images[0].fps = 0;
		assert_eq!(still.validate(), Ok(()), "a still image has no frame rate");

		// The packed-byte cap spans images: a 160×160 frame packs into 6,400 bytes, so images
		// of 12 and 13 frames hold 160,000 of the 163,840 bytes allowed.
		let large = |frames| StartImage {
			width: MAX_START_IMAGE_CELLS,
			height: MAX_START_IMAGE_CELLS,
			palette: vec!["#000000".into()],
			frames: vec![zeros(6_400); frames],
			fps: 12,
			cell: 1,
		};
		let mut full = StartScreen {
			images: vec![large(12), large(13)],
			..Default::default()
		};
		assert_eq!(full.validate(), Ok(()));
		full.images[0].frames.push(zeros(6_400));
		assert!(full.validate().is_err(), "frames over 160 KiB rejected");
	}

	#[test]
	fn output_distinguishes_omitted_null_and_value() {
		let omitted: StartScreenOutput = serde_json::from_str("{}").unwrap();
		assert_eq!(omitted.start_screen, None);
		let cleared: StartScreenOutput = serde_json::from_str(r#"{"start_screen":null}"#).unwrap();
		assert_eq!(cleared.start_screen, Some(None));
		let value = serde_json::to_string(&StartScreenOutput {
			output: crate::Output::default(),
			start_screen: Some(Some(screen())),
		})
		.unwrap();
		let parsed: StartScreenOutput = serde_json::from_str(&value).unwrap();
		assert_eq!(parsed.start_screen, Some(Some(screen())));
	}
}
