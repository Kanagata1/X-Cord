//! A single clipped mesh painted between the wallpaper and message rows.
use super::{design::mix, motion, spectrum};
use egui::{Color32 as C, Mesh, Pos2, Rect, Ui, Vec2, vec2};
use std::{f32::consts::TAU, sync::Arc};

#[derive(Clone, Copy, PartialEq)]
struct Scene {
	rect: Rect,
	kind: u8,
	count: u8,
	dark: bool,
	palette: [C; 4],
}

#[derive(Clone, Default)]
struct Layer {
	tick: Option<f64>,
	phase: f32,
	mesh: Option<(Scene, f32, Arc<Mesh>)>,
}

impl Layer {
	// Speed changes affect future movement only. Never catch up after a long
	// background interval or update twice during an egui layout retry.
	fn advance(&mut self, now: f64, speed: u8, animate: bool) {
		if !animate || speed == 0 {
			self.tick = None;
			return;
		}
		let Some(last) = self.tick else {
			self.tick = Some(now);
			return;
		};
		if now - last >= 1. / 120. {
			self.phase += (now - last).min(0.055) as f32 * (0.18 + 0.018 * speed.min(100) as f32);
			self.tick = Some(now);
		}
	}
}

pub(super) fn paint(ui: &Ui, rect: Rect, kind: u8, count: u8, speed: u8) {
	if !(1..=3).contains(&kind)
		|| count == 0
		|| !rect.is_finite()
		|| !rect.is_positive()
		|| !ui.is_rect_visible(rect)
	{
		return;
	}
	let style = Scene {
		rect,
		kind,
		count: count.min(100),
		dark: ui.visuals().dark_mode,
		palette: spectrum::colors(),
	};
	let now = ui.input(|i| i.time);
	let animate = speed > 0 && motion::visible_window(ui.ctx()) && !motion::reduced(ui.ctx());
	if animate {
		motion::background_frame(ui.ctx(), 16);
	}
	let id = ui.scope_id().with("xcord-chat-ambience");
	let mut layer = ui.data(|d| d.get_temp::<Layer>(id)).unwrap_or_default();
	layer.advance(now, speed, animate);
	let mesh = match &layer.mesh {
		Some((old, t, m)) if *old == style && *t == layer.phase => m.clone(),
		_ => {
			let m = Arc::new(render(style, layer.phase));
			layer.mesh = Some((style, layer.phase, m.clone()));
			m
		}
	};
	ui.data_mut(|d| d.insert_temp(id, layer));
	ui.painter_at(rect).add(mesh);
}

fn fade(c: C, k: f32) -> C {
	c.gamma_multiply(k.clamp(0., 1.))
}
fn axis(angle: f32) -> Vec2 {
	let (s, c) = angle.sin_cos();
	vec2(c, s)
}

fn glow(m: &mut Mesh, p: Pos2, r: f32, c: C) {
	let i = m.vertices.len() as u32;
	m.colored_vertex(p, c);
	let n = if r > 6. { 16 } else { 8 };
	for j in 0..n {
		m.colored_vertex(p + axis(TAU * j as f32 / n as f32) * r, C::TRANSPARENT);
		m.add_triangle(i, i + 1 + j, i + 1 + (j + 1) % n);
	}
}

// Feathered, tapered ice needles. A six-way crystal reuses one radial basis.
fn ray(m: &mut Mesh, a: Pos2, b: Pos2, width: f32, c: C) {
	let n = (b - a).normalized().rot90() * width;
	let i = m.vertices.len() as u32;
	for (p, w) in [(a, n), (b, n * 0.68)] {
		m.colored_vertex(p - w, C::TRANSPARENT);
		m.colored_vertex(p, c);
		m.colored_vertex(p + w, C::TRANSPARENT);
	}
	for j in i..i + 2 {
		m.add_triangle(j, j + 1, j + 3);
		m.add_triangle(j + 3, j + 1, j + 4);
	}
}

fn snow(m: &mut Mesh, s: Scene, t: f32) {
	let r = s.rect;
	let density = (r.area() / 540000.).clamp(0.30, 1.35);
	let count = (s.count as f32 * density * if s.kind == 3 { 0.44 } else { 0.64 }).ceil() as usize;
	let tint = if s.dark {
		C::from_rgb(207, 239, 255)
	} else {
		C::from_rgb(26, 83, 158)
	};
	for i in 0..count {
		let k = i as f32;
		let depth = (k * 0.381966 + 0.94).fract();
		let theta = k * 2.39;
		let progress = (k * 0.673 + 0.17 + t * (0.059 + depth * 0.152)).fract();
		let wind = (1.34 * t + theta).sin() * (0.018 + depth * 0.02);
		let x =
			(0.83 + k * 0.414214 + wind + 0.054 * (progress * TAU + theta).sin()).rem_euclid(1.);
		let pos = r.min + r.size() * vec2(x, progress);
		let edge = 1.0_f32
			.min(18. * progress)
			.min(18. * (1. - progress))
			.min(32. * x)
			.min(32. * (1. - x));
		let light = 0.85 + 0.15 * (theta + t * 2.).cos();
		let opacity = edge * light * (0.38 + 0.48 * depth);
		let color = fade(mix(tint, s.palette[i % 4], 0.14), opacity);
		if depth < 0.44 {
			glow(m, pos, 1.3 + 3. * depth, color);
			continue;
		}
		let size = 3.1 + depth * depth * 8.6;
		glow(m, pos, size * 1.6, fade(color, 0.19));
		let mut dir = axis(theta + t * (0.45 + depth) * if i % 2 == 0 { 1. } else { -1. });
		for _ in 0..6 {
			let arm = dir * size;
			let side = arm.rot90();
			ray(m, pos, pos + arm, 1.35, color);
			for sign in [-1., 1.] {
				ray(
					m,
					pos + arm * 0.52,
					pos + arm * 0.79 + side * (sign * 0.20),
					1.08,
					color,
				);
				if size > 9. {
					ray(
						m,
						pos + arm * 0.25,
						pos + arm * 0.42 + side * (sign * 0.18),
						0.94,
						color,
					);
				}
			}
			dir = dir * 0.5 + dir.rot90() * 0.8660254;
		}
		glow(m, pos, size * 0.23, color);
	}
}

fn comet(m: &mut Mesh, s: Scene, t: f32, i: usize) {
	let r = s.rect;
	let k = i as f32;
	let seed = [0.35, 0.56, 0.76, 0.42, 0.66, 0.24][i];
	let travel = (seed + t * (0.29 + 0.055 * (k * 0.618).fract())).fract();
	let span = [0.09, 0.39, 0.53, 0.24, 0.64, 0.72][i];
	let arc = |u: f32| r.min + r.size() * vec2(1.33 - 1.65 * u, span + (0.14 + 0.16 * u) * u);
	let point = arc(travel);
	let scale = (r.width() / 970.).clamp(0.54, 1.15) * (1. - 0.08 * (i % 3) as f32);
	let tint = mix(
		s.palette[i % 4],
		if s.dark {
			C::from_rgb(130, 234, 255)
		} else {
			C::from_rgb(41, 49, 188)
		},
		0.43,
	);
	let core = if s.dark {
		C::WHITE
	} else {
		C::from_rgb(42, 35, 135)
	};
	let strength = (travel * 6.).min(1.).min((1. - travel) * 6.) * (0.92 - 0.09 * (i % 3) as f32);
	let length = 0.185 + 0.022 * (i % 3) as f32;
	// Each slice of the trail has a transparent rim, a chromatic halo
	// and a thin bright spine. The tail follows the exact path of its head.
	let first = m.vertices.len() as u32;
	for step in 0..=26 {
		let u = step as f32 / 26.;
		let at = travel - length * u;
		let p = arc(at);
		let dir = (arc(at + 0.002) - p).normalized();
		let side = dir.rot90() * scale;
		let hue = 0.5 + 0.49 * (u * 5.7 + t * 2.6 + k * 2.44).sin();
		let col = mix(tint, spectrum::at(s.palette, hue), 0.35 + 0.47 * u);
		let a = strength * (1. - u).powi(2);
		let rim = fade(col, a * 0.48);
		let line = fade(mix(col, core, (1. - u) * 0.83), a);
		let width = 1.75 + u * 1.45;
		for (off, c) in [
			(-11., C::TRANSPARENT),
			(-width, rim),
			(0., line),
			(width, rim),
			(11., C::TRANSPARENT),
		] {
			m.colored_vertex(p + side * off, c);
		}
		if step != 0 {
			let j = first + (step - 1) * 5;
			for n in j..j + 4 {
				m.add_triangle(n, n + 1, n + 5);
				m.add_triangle(n + 5, n + 1, n + 6);
			}
		}
	}
	for j in 1..13 {
		let u = (j as f32 * 0.618 + t * 0.69).fract();
		let p = arc(travel - u * length) + vec2(0., (j as f32 * 4.3).sin() * u * 22. * scale);
		glow(
			m,
			p,
			1.5 + 1.6 * (1. - u),
			fade(tint, strength * (1. - u) * (u * 8.).min(1.)),
		);
	}
	glow(m, point, 29. * scale, fade(tint, strength * 0.24));
	glow(m, point, 12. * scale, fade(tint, strength * 0.84));
	for j in 0..4 {
		ray(
			m,
			point,
			point + axis(j as f32 * TAU * 0.25 + 0.19) * (10. * scale),
			1.28,
			fade(core, strength * 0.73),
		);
	}
	glow(m, point, 4.7 * scale, fade(core, strength));
}

fn render(s: Scene, t: f32) -> Mesh {
	let mut m = Mesh::default();
	let reserve = s.count as usize * 84 + 680;
	m.vertices.reserve(reserve);
	m.indices.reserve(reserve * 5);
	if matches!(s.kind, 1 | 3) {
		snow(&mut m, s, t)
	}
	if matches!(s.kind, 2 | 3) {
		let n = (usize::from(s.count) + 19) / 20 + 1;
		for i in 0..n.min(6) {
			comet(&mut m, s, t, i)
		}
	}
	m
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn paused_scene_does_not_jump_when_resumed() {
		let mut layer = Layer::default();
		layer.advance(1., 60, true);
		layer.advance(1.04, 60, true);
		let old = layer.phase;
		assert!(old > 0.);
		layer.advance(10., 60, false);
		layer.advance(20., 100, true);
		assert_eq!(layer.phase, old);
		layer.advance(20.05, 0, true);
		assert_eq!(layer.phase, old);
	}
	#[test]
	fn clipped_weather_geometry_is_finite_and_bounded() {
		for kind in 1..=3 {
			for dark in [true, false] {
				for t in [0., 0.25, 43.72] {
					let r = Rect::from_min_size(egui::pos2(150., 70.), vec2(1920., 1080.));
					let m = render(
						Scene {
							rect: r,
							kind,
							count: 100,
							dark,
							palette: [C::WHITE; 4],
						},
						t,
					);
					assert!(m.vertices.iter().all(|v| v.pos.is_finite()));
					assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
					assert!(
						m.vertices
							.iter()
							.any(|v| r.contains(v.pos) && v.color.a() > 0)
					);
					assert!(m.vertices.len() < 12000);
				}
			}
		}
	}
}
