//! A short, decorative launch animation. Only a painter layer is created:
//! opening the app never installs an input barrier or delays the main UI.
use super::{
	design::{self, mix},
	icons::{self, Icon},
	motion,
};
use egui::{
	Align2, Color32 as C, Context, Event, FontId, Id, LayerId, Mesh, Order, Painter, Pos2, Rect,
	Vec2, ViewportId, vec2,
};
use std::f32::consts::{PI, TAU};

const DURATION: f64 = 1.5;
const VIOLET: C = C::from_rgb(146, 105, 255);
const CYAN: C = C::from_rgb(103, 232, 255);
const PEACH: C = C::from_rgb(255, 194, 137);
const ROSE: C = C::from_rgb(255, 100, 159);
const INK: C = C::from_rgb(6, 7, 20);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Playback {
	Running(f64),
	Done,
}

fn memory_key() -> Id {
	Id::unique("xcord.launch.once")
}

/// Call from the root viewport after the app has drawn its regular UI.
pub fn show(ctx: &Context, enabled: bool) {
	if ctx.viewport_id() != ViewportId::ROOT || ctx.will_discard() {
		return;
	}
	let key = memory_key();
	let state = ctx.data(|d| d.get_temp::<Playback>(key));
	if state == Some(Playback::Done) {
		return;
	}
	let (visible, now, interacting) = ctx.input(|i| {
		let v = i.viewport();
		let active = i.events.iter().any(|e| {
			matches!(
				e,
				Event::Key { pressed: true, .. }
					| Event::PointerButton { pressed: true, .. }
					| Event::Text(_)
					| Event::MouseWheel { .. }
					| Event::Paste(_)
			)
		});
		(
			v.minimized != Some(true) && v.occluded != Some(true),
			i.time,
			active,
		)
	});
	if !enabled || motion::reduced(ctx) || interacting {
		ctx.data_mut(|d| d.insert_temp(key, Playback::Done));
		return;
	}
	let rect = ctx.content_rect();
	if !visible || !rect.is_finite() || rect.width().min(rect.height()) < 64. {
		return;
	}
	let start = match state {
		Some(Playback::Running(t)) => t,
		Some(Playback::Done) => return,
		None => {
			// The initial sizing pass can precede a slow window creation. Show
			// its backdrop, but start the clock only on a real subsequent frame.
			if ctx.cumulative_frame_nr() > 0 {
				ctx.data_mut(|d| d.insert_temp(key, Playback::Running(now)));
			}
			now
		}
	};
	let elapsed = now - start;
	if elapsed >= DURATION {
		ctx.data_mut(|d| d.insert_temp(key, Playback::Done));
		return;
	}
	preview(ctx, (elapsed / DURATION) as f32);
	ctx.request_repaint();
}

/// A deterministic, still image for the gallery. No playback state is changed.
pub fn preview(ctx: &Context, phase: f32) {
	let r = ctx.content_rect();
	if !phase.is_finite() || !r.is_finite() || !r.is_positive() || phase >= 1. {
		return;
	}
	let t = phase.max(0.);
	let mut painter =
		ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("xcord.launch.art")));
	let exit = smooth(0.76, 1., t);
	painter.set_opacity(1. - exit);
	let unit = r.width().min(r.height()).min(870.);
	let center = r.center() - vec2(0., unit * (0.059 + exit * 0.021));
	let mut art = Silk(Mesh::default());
	art.0.vertices.reserve(12000);
	art.0.indices.reserve(57000);
	art.backdrop(r, center, unit, t);
	for sign in [1., -1.] {
		art.ribbon(r, center, unit, t, sign);
	}
	art.dust(r, center, unit, t);
	art.assemble(center, unit, t);
	painter.add(art.0);
	brand(&painter, center, unit, t);
}

fn smooth(from: f32, to: f32, t: f32) -> f32 {
	let x = ((t - from) / (to - from)).clamp(0., 1.);
	x * x * (3. - 2. * x)
}
fn alpha(c: C, k: f32) -> C {
	c.gamma_multiply(k.clamp(0., 1.))
}
fn noise(i: u32) -> f32 {
	let k = i.wrapping_mul(2654435761);
	let k = (k ^ (k >> 16)).wrapping_mul(2246822519);
	((k ^ (k >> 13)) >> 8) as f32 / 16777216.
}

struct Silk(Mesh);
impl Silk {
	// A parametric strip with per-vertex shading, no image or shader upload.
	fn patch(&mut self, nx: usize, ny: usize, mut f: impl FnMut(f32, f32) -> (Pos2, C)) {
		let stride = nx as u32 + 1;
		for i in 0..=ny {
			for j in 0..=nx {
				let k = self.0.vertices.len() as u32;
				let (p, c) = f(j as f32 / nx as f32, i as f32 / ny as f32);
				self.0.colored_vertex(p, c);
				if i != 0 && j != 0 {
					self.0.add_triangle(k - stride - 1, k - stride, k);
					self.0.add_triangle(k - stride - 1, k, k - 1);
				}
			}
		}
	}

	fn halo(&mut self, p: Pos2, r: Vec2, c: C, n: u32) {
		if c.a() == 0 {
			return;
		}
		let k = self.0.vertices.len() as u32;
		self.0.colored_vertex(p, c);
		for i in 0..n {
			let d = Vec2::angled(TAU * i as f32 / n as f32);
			self.0.colored_vertex(p + d * r, C::TRANSPARENT);
			self.0.add_triangle(k, k + i + 1, k + (i + 1) % n + 1);
		}
	}

	fn glint(&mut self, p: Pos2, r: f32, c: C) {
		self.halo(p, Vec2::splat(r * 1.35), alpha(c, 0.24), 13);
		self.halo(p, vec2(1., 0.17) * r, c, 4);
		self.halo(p, vec2(0.17, 1.) * r, c, 4);
	}

	fn backdrop(&mut self, r: Rect, center: Pos2, u: f32, t: f32) {
		let bloom = 0.67 + 0.27 * smooth(0.04, 0.36, t);
		self.patch(44, 24, |x, y| {
			let p = r.min + r.size() * vec2(x, y);
			let d = (p - center) / u;
			let cool = 1. / (1. + 6. * (d - vec2(-0.49, -0.19)).length_sq());
			let warm = 1. / (1. + 8. * (d - vec2(0.49, 0.21)).length_sq());
			let core = 1. / (1. + 12. * d.length_sq());
			let c = mix(INK, C::from_rgb(30, 53, 133), cool * 0.46 * bloom);
			let c = mix(c, C::from_rgb(113, 44, 124), warm * 0.36 * bloom);
			let c = mix(c, C::from_rgb(71, 37, 158), core * 0.69 * bloom);
			let edge = (2. * x - 1.).powi(2) + (2. * y - 1.).powi(2);
			(p, mix(c, INK, edge.min(1.) * 0.56))
		});
		self.halo(
			center,
			vec2(0.46, 0.33) * u,
			alpha(VIOLET, 0.15 * bloom),
			64,
		);
	}

	fn ribbon(&mut self, r: Rect, p: Pos2, u: f32, t: f32, sign: f32) {
		let warm = sign < 0.;
		let (a, b, edge) = if warm {
			(ROSE, PEACH, C::from_rgb(255, 223, 174))
		} else {
			(CYAN, VIOLET, C::from_rgb(175, 235, 255))
		};
		let time = t * if warm { 1. } else { 0.966 };
		let front = -1.24 + 2.56 * smooth(-0.08, 0.69, time);
		let rise = smooth(0.04, 0.35, time);
		let calm = 1. - 0.47 * smooth(0.49, 0.93, time);
		// A sloped axis through the mark opens into a folded silk wave on
		// either side. The two fronts travel in opposite directions.
		self.patch(20, 126, |cross, along| {
			let dx = along * 2. - 1.;
			let x = dx * r.width() * 0.51;
			let dist = x / u;
			let k = dist.abs();
			let outward = dist.signum();
			let swing = 0.094 * (k * 5.7 + time * 2.7 + sign).sin();
			let slope = (dist * 3.1).tanh() * (0.245 + swing * rise);
			let curl = 0.074 * dist * (dist * 7.8 - time * 1.85 + 1.6 * sign).cos();
			let path = sign * (slope + curl);
			let fold = (dist * 5.3 - time * 2.7 + sign).cos();
			let width = (0.011 + 0.165 * (1. - (-k * 3.7).exp())) * (0.28 + 0.79 * fold.abs());
			let y = path + (cross - 0.44) * width;
			let x_wave = x + u * 0.091 * outward * (cross - 0.5) * fold * smooth(0., 0.28, k);
			let travel = if warm { dx } else { -dx };
			let seen = 1. - smooth(front - 0.29, front, travel);
			let head = 1. - smooth(0., 0.31, (travel - front + 0.13).abs());
			let tint = mix(a, b, smooth(-0.41, 0.49, dist));
			let weave = 0.5 + 0.5 * (10. * dist + time * 2. + 3.4 * cross).cos();
			let light = (0.33 + 0.67 * weave) * calm;
			let silk = (1. - cross).powi(3) + 0.23 * (PI * cross).sin();
			let rim = if cross == 0. {
				0.77
			} else if cross == 1. {
				0.28
			} else {
				0.
			};
			let color = mix(tint, edge, rim * 0.8 + head * 0.28);
			let k = seen * (rim * 0.77 + silk * 0.59) * (light + head * 0.45);
			(p + vec2(x_wave, y * u), alpha(color, k))
		});
	}

	fn dust(&mut self, r: Rect, p: Pos2, u: f32, t: f32) {
		for i in 0..114 {
			let k = noise(i + 1);
			let speed = 0.36 + 0.6 * k;
			let pos = r.min + r.size() * vec2(noise(i + 301), noise(i + 771));
			let pos = pos + u * vec2(0.018 * (t * 2.7 + 6. * k).sin(), -0.058 * t * speed);
			let edge = smooth(0.13, 0.28, pos.distance(p) / u);
			let size = (0.0011 + 0.002 * k) * (u.max(320.));
			let power = 0.51 + 0.45 * (t * 4. + noise(i + 831) * TAU).cos();
			let color = alpha(
				mix(if pos.x < p.x { CYAN } else { PEACH }, C::WHITE, 0.37),
				edge * power,
			);
			if i % 13 == 0 {
				self.glint(pos, size * 2.4, color)
			} else {
				self.halo(pos, Vec2::splat(size), color, 6)
			}
		}
		// A single, short radial spray accompanies the crossover.
		let flash = smooth(0.305, 0.41, t) * (1. - smooth(0.48, 0.83, t));
		if flash <= 0. {
			return;
		}
		for i in 0..48 {
			let d = Vec2::angled(noise(218 + i) * TAU);
			let speed = noise(177 + i);
			let reach = smooth(0.26, 0.77 + speed * 0.16, t);
			let q = p + d * u * (0.051 + reach * (0.10 + speed * 0.31));
			let c = mix(
				if i % 2 == 0 { PEACH } else { CYAN },
				C::WHITE,
				noise(i + 111),
			);
			self.halo(
				q,
				Vec2::splat((0.0016 + 0.0027 * speed) * u),
				alpha(c, flash),
				6,
			);
		}
	}

	fn assemble(&mut self, p: Pos2, u: f32, t: f32) {
		let reveal = smooth(0.13, 0.335, t);
		let intensity = reveal * (1. - smooth(0.336, 0.447, t));
		let hit = smooth(0.245, 0.34, t) * (1. - smooth(0.34, 0.56, t));
		if intensity > 0. {
			for side in [1., -1.] {
				let from = if side > 0. { CYAN } else { ROSE };
				let to = if side > 0. { C::WHITE } else { PEACH };
				// Each luminous stroke shortens to one diagonal of the X.
				self.patch(28, 6, |a, b| {
					let z = a * 2. - 1.;
					let span = 0.052 + (1. - reveal) * 0.18;
					let x = z * span - side * (1. - reveal) * 0.27;
					let y = x * side + (b - 0.5) * (0.018 + reveal * 0.029);
					let c = mix(from, to, a);
					let k = (1. - z.powi(8)) * (PI * b).sin();
					(p + vec2(x, y) * u, alpha(c, intensity * k))
				});
			}
		}
		let pool = smooth(0.18, 0.39, t) * (1. - smooth(0.71, 1., t));
		self.halo(p, Vec2::splat(0.235 * u), alpha(VIOLET, pool * 0.52), 54);
		self.halo(
			p + vec2(0., 0.105 * u),
			vec2(0.109, 0.012) * u,
			alpha(VIOLET, pool * 0.29),
			32,
		);
		if hit > 0. {
			self.halo(p, Vec2::splat(0.149 * u), alpha(PEACH, hit * 0.75), 46);
			self.halo(p, vec2(0.46, 0.006) * u, alpha(C::WHITE, hit * 0.86), 4);
			self.halo(p, vec2(0.31, 0.027) * u, alpha(PEACH, hit * 0.39), 8);
		}
	}
}

fn brand(p: &Painter, center: Pos2, u: f32, t: f32) {
	let appear = smooth(0.27, 0.405, t);
	if appear <= 0. {
		return;
	}
	let mut mark = p.clone();
	mark.multiply_opacity(appear);
	let pop = 0.58 + 0.49 * appear - 0.07 * smooth(0.4, 0.57, t);
	let size = u * 0.142 * pop;
	let rect = Rect::from_center_size(center, Vec2::splat(size));
	// XCord includes its own gradient, corner radii and star in the asset.
	icons::paint(&mark, Icon::XCord, rect, C::WHITE);
	let pulse = smooth(0.38, 0.49, t) * (1. - smooth(0.49, 0.69, t));
	if pulse > 0. {
		let mut sparkle = Silk(Mesh::default());
		sparkle.glint(
			center + vec2(0.287, 0.009) * size,
			size * 0.163,
			alpha(C::WHITE, pulse),
		);
		mark.add(sparkle.0);
	}
	let title = smooth(0.336, 0.505, t);
	if title <= 0. {
		return;
	}
	let pos = center + vec2(0., u * (0.149 + 0.027 * (1. - title)));
	let font = FontId::new(0.071 * u, design::semibold_family(p.ctx()));
	let mut type_layer = p.clone();
	type_layer.multiply_opacity(title);
	type_layer.text(
		pos,
		Align2::CENTER_CENTER,
		"X-Cord",
		font,
		C::from_rgb(251, 249, 255),
	);
}

#[cfg(test)]
mod tests {
	use super::*;
	use egui::{RawInput, Shape};

	fn frame(ctx: &Context, now: f64, enabled: bool, events: Vec<Event>) -> usize {
		let mut output = ctx.run_ui(
			RawInput {
				time: Some(now),
				screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(640., 360.))),
				events,
				..Default::default()
			},
			|ui| show(ui.ctx(), enabled),
		);
		output.textures_delta.clear();
		output
			.shapes
			.iter()
			.filter(|s| matches!(s.shape, Shape::Mesh(_)))
			.count()
	}

	#[test]
	fn launch_is_once_per_context_even_after_a_slow_sizing_pass() {
		let ctx = Context::default();
		assert!(frame(&ctx, 0., true, vec![]) > 0);
		assert!(frame(&ctx, 5., true, vec![]) > 0);
		assert!(frame(&ctx, 5.9, true, vec![]) > 0);
		assert_eq!(frame(&ctx, 6.51, true, vec![]), 0);
		assert_eq!(frame(&ctx, 7., true, vec![]), 0);
		assert!(frame(&Context::default(), 7., true, vec![]) > 0);
	}
	#[test]
	fn disabled_reduced_and_input_all_skip_the_intro() {
		let ctx = Context::default();
		assert_eq!(frame(&ctx, 0., false, vec![]), 0);
		assert_eq!(frame(&ctx, 1., true, vec![]), 0);
		let ctx = Context::default();
		motion::set_reduced(&ctx, true);
		assert_eq!(frame(&ctx, 0., true, vec![]), 0);
		let ctx = Context::default();
		assert!(frame(&ctx, 0., true, vec![]) > 0);
		assert_eq!(frame(&ctx, 0.1, true, vec![Event::Text("x".into())]), 0);
		assert_eq!(frame(&ctx, 0.2, true, vec![]), 0);
	}
	#[test]
	fn preview_keeps_playback_untouched_and_geometry_finite() {
		let ctx = Context::default();
		for t in [0., 0.15, 0.32, 0.48, 0.62, 0.91, 1.] {
			let mut out = ctx.run_ui(
				RawInput {
					screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1270., 720.))),
					..Default::default()
				},
				|ui| preview(ui.ctx(), t),
			);
			out.textures_delta.clear();
			let mut painted = false;
			for shape in out.shapes {
				if let Shape::Mesh(m) = shape.shape {
					painted = true;
					assert!(m.vertices.iter().all(|v| v.pos.is_finite()));
					assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
				}
			}
			assert_eq!(painted, t < 1.);
			assert!(ctx.data(|d| d.get_temp::<Playback>(memory_key())).is_none());
		}
	}
}
