//! Decorative surfaces are independent of media. Paint one panorama per
//! viewport, then let it show through the free space around fitted frames.
//! Nothing here reads a camera, screen texture, or user profile.
use crate::{
	design::{self, mix},
	scene, spectrum,
};
use egui::{Color32 as C, Rect, StrokeKind, Ui};

const INK: C = C::from_rgb(10, 11, 26);

// Stage labels stay light in both modes. Rein in white/pastel accents so that
// status text remains readable even with a very bright custom colour.
fn shade(base: C, accent: C, strength: f32) -> C {
	let tint = mix(base, accent.to_opaque(), strength);
	if design::contrast(tint, design::STAGE_MUTED) >= 4.5 {
		return tint;
	}
	let mut c = tint;
	for _ in 0..5 {
		c = mix(c, INK, 0.15);
		if design::contrast(c, design::STAGE_MUTED) >= 4.5 {
			break;
		}
	}
	c
}

fn colors(ui: &Ui) -> [C; 4] {
	let p = design::palette(ui);
	let base = mix(
		INK,
		p.chat.to_opaque(),
		if ui.visuals().dark_mode { 0.19 } else { 0.06 },
	);
	let accent = p.accent.to_opaque();
	let stops = if scene::active() {
		if scene::state()[0] >= 6 {
			spectrum::colors()
		} else {
			let tone = scene::tone();
			[tone, accent, mix(tone, accent, 0.45), tone]
		}
	} else {
		[accent, p.text_strong, accent, p.positive]
	};
	[
		shade(base, stops[0], 0.23),
		shade(base, stops[1], 0.065),
		shade(base, stops[2], 0.11),
		shade(base, stops[3], 0.205),
	]
}

pub(super) fn plate(ui: &Ui) -> C {
	let colors = colors(ui);
	mix(colors[0], colors[1], 0.35)
}
pub(super) fn button(ui: &Ui) -> C {
	shade(plate(ui), C::WHITE, 0.085)
}

/// This stays behind all images, including zoomed video and detached viewers.
pub(super) fn background(ui: &Ui, r: Rect) {
	if !r.is_positive() || !ui.is_rect_visible(r) {
		return;
	}
	let p = ui.painter();
	p.rect_filled(r, 0, design::stage_fill_color(ui));
	let stops = colors(ui);
	p.add(spectrum::lacquer(r, 0., stops, 1., 0.));
	let settings = scene::state();
	if scene::banner() && settings[1] != 0 {
		// A still, cached frame. No animated weather or extra wake-ups
		// competing with capture / decoding while sharing the screen.
		let light = f32::from(settings[1]) * 0.01;
		scene::panorama(ui, r, settings[0], 0, 0.58 * light, 0.58);
		let mut m = egui::Mesh::default();
		for (i, (y, dim)) in [
			(0., 0.79),
			(0.22, 0.41),
			(0.57, 0.29),
			(0.79, 0.38),
			(1., 0.77),
		]
		.into_iter()
		.enumerate()
		{
			let col = INK.gamma_multiply(dim);
			m.colored_vertex(r.left_top() + egui::vec2(0., r.height() * y), col);
			m.colored_vertex(r.right_top() + egui::vec2(0., r.height() * y), col);
			if i > 0 {
				let k = 2 * i as u32;
				m.add_triangle(k - 2, k - 1, k);
				m.add_triangle(k - 1, k, k + 1);
			}
		}
		p.add(m);
	}
}

pub(super) enum Tile {
	Video,
	Avatar,
	Invite,
	Paused,
}

pub(super) fn tile(ui: &Ui, r: Rect, kind: Tile) {
	if !r.is_positive() || !ui.is_rect_visible(r) {
		return;
	}
	let stops = colors(ui);
	let (opacity, sheen, rim) = match kind {
		Tile::Video => (0.19, 0.008, 20),
		Tile::Avatar => (0.68, 0.084, 53),
		Tile::Invite => (0.88, 0.061, 44),
		Tile::Paused => (1., 0.047, 41),
	};
	let p = ui.painter();
	p.add(spectrum::lacquer(r, 8., stops, opacity, sheen));
	p.rect_stroke(r, 8, (1., C::from_white_alpha(rim)), StrokeKind::Inside);
}

#[cfg(feature = "demo")]
impl crate::MessagingUi {
	/// Watch an offline participant's synthetic stream. No microphone,
	/// capture source, network command or stream session is created.
	pub fn preview_share(&mut self, ctx: &egui::Context, state: &mut client_core::State) {
		if !state.demo {
			return;
		}
		self.dm_call_heights[1] = 402;
		let own = state.user.as_ref().map(|u| u.id);
		let Some(call) = state.voice.active.as_mut() else {
			return;
		};
		let Some(p) = call.participants.iter_mut().find(|p| Some(p.user) != own) else {
			return;
		};
		let peer = p.user;
		p.streaming = true;
		let channel = call.channel;
		for entry in &mut state.voice.roster {
			if entry.channel == channel && entry.participant.user == peer {
				entry.participant.streaming = true;
			}
		}
		if !state.voice.active.as_ref().is_some_and(|c| c.watches(peer))
			&& state.watch_stream(peer).is_none()
		{
			return;
		}
		let Some(slot) = self
			.voice_streams
			.iter_mut()
			.find(|s| s.streamer == Some(peer) || s.streamer.is_none())
		else {
			return;
		};
		let key = egui::Id::unique("xcord.preview.synthetic-share");
		let texture = ctx
			.data(|d| d.get_temp::<egui::TextureHandle>(key))
			.unwrap_or_else(|| {
				let texture = ctx.load_texture(
					"xcord.preview.ember",
					sample_frame(),
					egui::TextureOptions::LINEAR,
				);
				ctx.data_mut(|d| d.insert_temp(key, texture.clone()));
				texture
			});
		*slot = crate::voice::WatchedStream {
			streamer: Some(peer),
			texture: Some(egui::load::SizedTexture::from_handle(&texture)),
			status: "",
		};
		self.voice_focus = Some(crate::voice::StageFocus::Stream(peer));
	}
}

#[cfg(feature = "demo")]
fn sample_frame() -> egui::ColorImage {
	let im = image::load_from_memory(include_bytes!("../../../assets/xcord/ember.png"))
		.expect("bundled demo frame")
		.into_rgba8();
	egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im)
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn muted_text_keeps_its_contrast_on_bright_stage_accents() {
		for c in [C::WHITE, C::RED, C::GREEN, C::BLUE, C::YELLOW] {
			let fill = shade(mix(INK, C::WHITE, 0.19), c, 0.23);
			assert!(design::contrast(fill, design::STAGE_MUTED) >= 4.5);
		}
	}
	#[cfg(feature = "demo")]
	#[test]
	fn offline_share_is_idempotent_and_does_not_open_capture() {
		let mut ui = crate::MessagingUi::default();
		let ctx = egui::Context::default();
		let mut state = test_support::call_demo_state();
		ui.preview_share(&ctx, &mut state);
		let id = ui.voice_streams[0].texture.unwrap().id;
		ui.preview_share(&ctx, &mut state);
		assert_eq!(ui.voice_streams[0].texture.unwrap().id, id);
		assert_eq!(
			ui.voice_streams
				.iter()
				.filter(|s| s.texture.is_some())
				.count(),
			1
		);
		assert!(!ui.screen.busy);
		let mut state = test_support::call_demo_state();
		state.demo = false;
		let mut production = crate::MessagingUi::default();
		production.preview_share(&ctx, &mut state);
		assert!(production.voice_streams.iter().all(|s| s.texture.is_none()));
	}
}
