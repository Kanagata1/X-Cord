
use egui::emath::GuiRounding;
use extensions::{StartImage, StartScreen, StartWindow};
use std::{sync::Arc, time::Duration};

const BOTTOM_PADDING: f32 = 32.0;
const BELOW_ESTIMATE: f32 = 80.0;
const TEXT_ESTIMATE: f32 = 80.0;
const DEFAULT_HEADER: f32 = 124.0;
const HEADER_GAP: f32 = 20.0;

pub struct DecodedStartScreen {
	screen: StartScreen,
	images: Vec<Image>,
}

impl DecodedStartScreen {
	pub fn new(screen: StartScreen) -> Option<Self> {
		screen.validate().ok()?;
		let images = screen.images.iter().map(Image::decode).collect();
		Some(Self { screen, images })
	}

	pub fn screen(&self) -> &StartScreen {
		&self.screen
	}
}

struct Image {
	size: [usize; 2],
	palette: [Paint; 4],
	frames: Vec<Vec<u8>>,
	fps: f64,
	cell: f32,
}

impl Image {
	fn decode(image: &StartImage) -> Self {
		let size = [usize::from(image.width), usize::from(image.height)];
		let mut palette = [Paint::Fixed(egui::Color32::TRANSPARENT); 4];
		for (slot, value) in palette[1..].iter_mut().zip(&image.palette) {
			*slot = paint(value);
		}
		Self {
			size,
			palette,
			frames: image
				.frames
				.iter()
				.map(|frame| indices(frame, size[0] * size[1]))
				.collect(),
			fps: f64::from(image.fps),
			cell: f32::from(image.cell),
		}
	}

	fn frame(&self, elapsed: f64) -> usize {
		if self.frames.len() < 2 {
			return 0;
		}
		(elapsed * self.fps) as usize % self.frames.len()
	}

	fn next_frame(&self, elapsed: f64) -> Option<Duration> {
		(self.frames.len() > 1).then(|| {
			let next = ((elapsed * self.fps).floor() + 1.0) / self.fps;
			Duration::from_secs_f64((next - elapsed).max(0.0))
		})
	}

	fn pixels(&self, frame: usize, accent: egui::Color32) -> egui::ColorImage {
		let colors = self.palette.map(|paint| match paint {
			Paint::Fixed(color) => color,
			Paint::Accent(alpha) => {
				let [r, g, b, _] = accent.to_srgba_unmultiplied();
				egui::Color32::from_rgba_unmultiplied(r, g, b, alpha)
			}
		});
		egui::ColorImage::new(
			self.size,
			self.frames[frame]
				.iter()
				.map(|index| colors[usize::from(*index)])
				.collect(),
		)
	}

	fn extent(&self, cell: f32) -> egui::Vec2 {
		egui::vec2(self.size[0] as f32 * cell, self.size[1] as f32 * cell)
	}
}

fn stack(images: &[Image], cell: impl Fn(&Image) -> f32) -> egui::Vec2 {
	images.iter().fold(egui::Vec2::ZERO, |stack, image| {
		let size = image.extent(cell(image));
		egui::vec2(stack.x.max(size.x), stack.y + size.y)
	})
}

fn indices(frame: &str, cells: usize) -> Vec<u8> {
	let mut indices = Vec::with_capacity(cells.next_multiple_of(4));
	let (mut bits, mut held) = (0u32, 0u32);
	for value in frame.bytes().map_while(sextet) {
		bits = (bits << 6) | u32::from(value);
		held += 6;
		if held >= 8 {
			held -= 8;
			let byte = (bits >> held) as u8;
			indices.extend([byte >> 6, (byte >> 4) & 3, (byte >> 2) & 3, byte & 3]);
		}
	}
	indices.resize(cells, 0);
	indices
}

fn sextet(symbol: u8) -> Option<u8> {
	Some(match symbol {
		b'A'..=b'Z' => symbol - b'A',
		b'a'..=b'z' => symbol - b'a' + 26,
		b'0'..=b'9' => symbol - b'0' + 52,
		b'+' => 62,
		b'/' => 63,
		_ => return None,
	})
}

#[derive(Clone, Copy)]
enum Paint {
	Fixed(egui::Color32),
	Accent(u8),
}

fn paint(value: &str) -> Paint {
	let channel = |text: &str, at: usize| {
		text.get(at..at + 2)
			.and_then(|hex| u8::from_str_radix(hex, 16).ok())
	};
	if let Some(rest) = value.strip_prefix("accent") {
		return Paint::Accent(
			rest.strip_prefix(':')
				.and_then(|alpha| channel(alpha, 0))
				.unwrap_or(u8::MAX),
		);
	}
	match (channel(value, 1), channel(value, 3), channel(value, 5)) {
		(Some(r), Some(g), Some(b)) => Paint::Fixed(egui::Color32::from_rgba_unmultiplied(
			r,
			g,
			b,
			channel(value, 7).unwrap_or(u8::MAX),
		)),
		_ => Paint::Fixed(egui::Color32::TRANSPARENT),
	}
}

#[derive(Default)]
pub struct StartScreenView {
	playing: Option<Playing>,
	lift: f32,
	copy_top: f32,
	text: f32,
	below: f32,
	window: Option<StartWindow>,
	shown: bool,
}

struct Playing {
	screen: Arc<DecodedStartScreen>,
	start: f64,
	accent: egui::Color32,
	textures: Vec<(egui::TextureHandle, usize)>,
}

impl StartScreenView {
	pub fn lift(&self) -> f32 {
		self.lift
	}

	pub fn window(&self) -> Option<StartWindow> {
		self.window.filter(|_| self.shown)
	}

	pub fn end(&mut self, ui: &egui::Ui) {
		self.below = (ui.cursor().min.y - self.copy_top - self.text).max(0.0);
	}

	pub fn header(
		&mut self,
		ui: &mut egui::Ui,
		screen: Option<Arc<DecodedStartScreen>>,
		logo: impl FnOnce(&mut egui::Ui),
		title: &str,
		subtitle: &str,
	) {
		self.shown = true;
		let p = crate::design::palette(ui);
		let top = ui.cursor().min.y;
		self.window = screen.as_ref().and_then(|screen| screen.screen.window);
		let Some(screen) = screen else {
			self.playing = None;
			self.lift = 0.0;
			logo(ui);
			ui.add_space(HEADER_GAP);
			self.copy_top = ui.cursor().min.y;
			ui.add(
				egui::Label::new(crate::design::semibold(ui, title, 24.0).color(p.text_strong))
					.truncate(),
			);
			ui.add_space(8.0);
			ui.add(
				egui::Label::new(egui::RichText::new(subtitle).size(15.0).color(p.muted))
					.truncate(),
			);
			self.text = ui.cursor().min.y - self.copy_top;
			return;
		};
		let mut gap = 0.0;
		if screen.images.is_empty() {
			self.playing = None;
		} else {
			self.images(ui, &screen);
			gap = HEADER_GAP;
		}
		self.copy_top = ui.cursor().min.y;
		if let Some(text) = &screen.screen.title {
			ui.add_space(gap);
			ui.add(
				egui::Label::new(crate::design::semibold(ui, text, 24.0).color(p.text_strong))
					.truncate(),
			);
			gap = 8.0;
		}
		if let Some(text) = &screen.screen.subtitle {
			ui.add_space(gap);
			ui.add(
				egui::Label::new(egui::RichText::new(text).size(15.0).color(p.muted)).truncate(),
			);
		}
		self.text = ui.cursor().min.y - self.copy_top;
		self.lift = ((ui.cursor().min.y - top - DEFAULT_HEADER) * 0.5).max(0.0);
	}

	fn images(&mut self, ui: &mut egui::Ui, screen: &Arc<DecodedStartScreen>) {
		let now = ui.input(|input| input.time);
		let accent = crate::design::palette(ui).accent;
		if self
			.playing
			.as_ref()
			.is_none_or(|playing| !Arc::ptr_eq(&playing.screen, screen) || playing.accent != accent)
		{
			// An accent change re-colors the textures without restarting the animation.
			let start = self
				.playing
				.as_ref()
				.filter(|playing| Arc::ptr_eq(&playing.screen, screen))
				.map_or(now, |playing| playing.start);
			let textures = screen
				.images
				.iter()
				.map(|image| {
					let texture = ui.ctx().load_texture(
						"start-screen-image",
						image.pixels(0, accent),
						egui::TextureOptions::NEAREST,
					);
					(texture, 0)
				})
				.collect();
			self.playing = Some(Playing {
				screen: screen.clone(),
				start,
				accent,
				textures,
			});
		}
		let Some(playing) = &mut self.playing else {
			return;
		};
		let below = if self.below > 0.0 {
			self.below
		} else {
			BELOW_ESTIMATE
		};
		let text = if self.text > 0.0 {
			self.text
		} else {
			TEXT_ESTIMATE
		};
		// Everything but the images, measured from where they start, so a short window
		// shrinks them — to nothing if it must — never a control below.
		let room = ui.max_rect().bottom() - ui.cursor().min.y - text - below - BOTTOM_PADDING;
		let pixels_per_point = ui.pixels_per_point();
		// A cell of whole physical pixels prints every cell of an image the same size.
		let crisp = |image: &Image| (image.cell * pixels_per_point).round().max(1.0);
		let natural = stack(&screen.images, |image| crisp(image) / pixels_per_point);
		let scale = (ui.available_width() / natural.x)
			.min(room / natural.y)
			.min(1.0);
		if scale <= 0.0 {
			return;
		}
		// Scaled cells stay whole physical pixels until they would fall under one.
		let scaled = |image: &Image| {
			let pixels = crisp(image) * scale;
			if pixels >= 1.0 {
				pixels.floor() / pixels_per_point
			} else {
				pixels / pixels_per_point
			}
		};
		let (rect, _) = ui.allocate_exact_size(stack(&screen.images, scaled), egui::Sense::hover());
		let mut top = rect.min.round_to_pixels(pixels_per_point).y;
		let elapsed = now - playing.start;
		let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
		for (image, (texture, shown)) in screen.images.iter().zip(&mut playing.textures) {
			let frame = image.frame(elapsed);
			if *shown != frame {
				texture.set(image.pixels(frame, accent), egui::TextureOptions::NEAREST);
				*shown = frame;
			}
			if let Some(wait) = image.next_frame(elapsed) {
				ui.ctx().request_repaint_after(wait);
			}
			let size = image.extent(scaled(image));
			let min =
				egui::pos2(rect.center().x - size.x * 0.5, top).round_to_pixels(pixels_per_point);
			top += size.y;
			ui.painter().image(
				texture.id(),
				egui::Rect::from_min_size(min, size),
				uv,
				egui::Color32::WHITE,
			);
		}
	}

	pub fn retire(&mut self) {
		if !std::mem::take(&mut self.shown) {
			*self = Self::default();
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn frames_decode_msb_first_into_palette_indices() {
		let image = |width, height, frame: &str| StartImage {
			width,
			height,
			palette: vec!["#ffffff".into()],
			frames: vec![frame.into()],
			fps: 12,
			cell: 3,
		};
		let screen = DecodedStartScreen::new(StartScreen {
			// 0b01_10_11_00: the first cell sits in the two most significant bits.
			// 0b01_01_01_10, 0b11_00_00_00: the second byte holds one cell, then padding.
			images: vec![image(2, 2, "bA=="), image(5, 1, "VsA=")],
			..Default::default()
		})
		.expect("valid screen");
		assert_eq!(screen.images[0].frames, [vec![1, 2, 3, 0]]);
		assert_eq!(screen.images[1].frames, [vec![1, 1, 1, 2, 3]]);
	}
}
