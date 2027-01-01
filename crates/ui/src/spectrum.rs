//! Mesh wallpapers. Only visible shapes are built and the color field is sampled
//! on a coarse grid. No desktop capture, wallpaper I/O, or per-pixel CPU effects.
use super::{
	design::{self, mix},
	motion,
};
use egui::{Color32 as C, Mesh, Rect, Shape, Ui, Vec2, pos2, vec2};
use model::Spectrum;
use std::f32::consts::PI;
thread_local! {static ACTIVE:std::cell::Cell<Spectrum>=std::cell::Cell::new(Spectrum::default());}
pub(super) fn get() -> Spectrum {
	ACTIVE.get()
}
pub(super) fn sync(mut s: Spectrum) {
	s.flow = s.flow.min(100);
	s.pattern = s.pattern.min(4);
	s.direction = s.direction.min(3);
	s.tint = s.tint.min(100);
	s.density = s.density.min(100);
	s.edge = s.edge.min(100);
	ACTIVE.set(s);
}
pub(super) fn colors() -> [C; 4] {
	get().stops.map(|[r, g, b]| C::from_rgb(r, g, b))
}
pub(super) fn at(palette: [C; 4], at: f32) -> C {
	let f = at.clamp(0., 1.) * 3.;
	let n = (f as usize).min(2);
	mix(palette[n], palette[n + 1], f - n as f32)
}
pub(super) fn phase(ui: &Ui) -> f32 {
	let flow = get().flow;
	if flow == 0 || motion::reduced(ui.ctx()) || !motion::visible_window(ui.ctx()) {
		return 0.;
	}
	motion::background_frame(ui.ctx(), 32);
	(ui.input(|i| i.time) % 100000.0) as f32 * (flow as f32 * 0.008)
}
fn grid(r: Rect, nx: u32, ny: u32, mut vertex: impl FnMut(f32, f32) -> C) -> Mesh {
	let mut m = Mesh::default();
	m.vertices.reserve(((nx + 1) * (ny + 1)) as usize);
	m.indices.reserve((nx * ny * 6) as usize);
	for j in 0..=ny {
		let y = j as f32 / ny as f32;
		for i in 0..=nx {
			let x = i as f32 / nx as f32;
			m.colored_vertex(r.min + r.size() * vec2(x, y), vertex(x, y));
			if i > 0 && j > 0 {
				let k = j * (nx + 1) + i;
				m.add_triangle(k - nx - 2, k - nx - 1, k);
				m.add_triangle(k - nx - 2, k, k - 1);
			}
		}
	}
	m
}
fn coordinate(x: f32, y: f32, dir: u8) -> f32 {
	match dir {
		1 => 0.62 * x + 0.38 * y,
		2 => y,
		3 => 1. - x,
		_ => x,
	}
}
// A triangulated rounded surface. Specular highlights stay outside the text.
pub(super) fn lacquer(r: Rect, radius: f32, stops: [C; 4], alpha: f32, glow: f32) -> Shape {
	if !r.is_positive() {
		return Shape::Noop;
	}
	let radius = radius.min(0.5 * r.width().min(r.height())).max(0.);
	let mut m = Mesh::default();
	let dir = get().direction;
	// Curved ends need their own samples. A uniform grid clips long pills diagonally.
	for i in 0..=32 {
		let arc = |step: usize| radius * (1. - (step as f32 * PI / 16.).cos());
		let px = match i {
			0..=7 => arc(i),
			8..=24 => radius + (r.width() - 2. * radius) * (i - 8) as f32 / 16.,
			_ => r.width() - arc(32 - i),
		};
		let x = px / r.width();
		let dx = px.min(r.width() - px).max(0.);
		let inset = if dx >= radius {
			0.
		} else {
			radius - (radius * radius - (radius - dx).powi(2)).max(0.).sqrt()
		};
		for (j, h) in [0., 0.17, 0.68, 1.].into_iter().enumerate() {
			let y = inset + h * (r.height() - 2. * inset);
			let col = at(stops, coordinate(x, h, dir));
			let c = mix(col, C::WHITE, glow * (1. - h).powi(5));
			m.colored_vertex(r.min + vec2(x * r.width(), y), c.gamma_multiply(alpha));
			if i > 0 && j > 0 {
				let k = (i * 4 + j) as u32;
				m.add_triangle(k - 5, k - 4, k);
				m.add_triangle(k - 5, k, k - 1);
			}
		}
	}
	Shape::mesh(m)
}
pub(super) fn rim(r: Rect, radius: f32, thickness: f32, palette: [C; 4], strength: f32) -> Shape {
	if !r.is_positive() || strength <= 0. {
		return Shape::Noop;
	}
	let radius = radius.min(0.5 * r.width().min(r.height())).max(0.8);
	let mut m = Mesh::default();
	let dir = get().direction;
	let corners = [
		r.left_top() + vec2(radius, radius),
		r.right_top() + vec2(-radius, radius),
		r.right_bottom() - vec2(radius, radius),
		r.left_bottom() + vec2(radius, -radius),
	];
	let mut emit = |q: egui::Pos2, normal: Vec2| {
		let k = m.vertices.len() as u32;
		let d = q - r.min;
		let t = coordinate(d.x / r.width(), d.y / r.height(), dir);
		let col = mix(at(palette, t), C::WHITE, 0.16);
		for (offset, a) in [
			(-0.65, 0.),
			(0., 0.98),
			(thickness, 0.83),
			(thickness + 0.8, 0.),
		] {
			m.colored_vertex(q - normal * offset, col.gamma_multiply(strength * a));
		}
		if k > 0 {
			for j in 1..4 {
				let n = k + j;
				m.add_triangle(n - 5, n - 4, n);
				m.add_triangle(n - 5, n, n - 1);
			}
		}
	};
	for i in 0..4 {
		let a = PI + PI * 0.5 * i as f32;
		for j in 0..=8 {
			let normal = Vec2::angled(a + PI * 0.5 * j as f32 / 8.);
			emit(corners[i] + normal * radius, normal);
		}
		let normal = Vec2::angled(a + PI * 0.5);
		let next = corners[(i + 1) % 4];
		for j in 1..=12 {
			emit(
				corners[i] + (next - corners[i]) * (j as f32 / 12.) + normal * radius,
				normal,
			);
		}
	}
	Shape::mesh(m)
}
pub(super) fn poster(ui: &Ui, r: Rect, n: u8, radius: u8, alpha: f32) {
	let stops = super::collection::default_colors(n);
	ui.painter()
		.add(lacquer(r, radius as f32, stops, alpha, 0.4));
	let inside = ui
		.painter()
		.with_clip_rect(r.shrink(2.).intersect(ui.clip_rect()));
	let at = r.min + r.size() * vec2(0.78, 0.5);
	let size = r.height() * 0.32;
	if n == 8 {
		for j in 0..3 {
			let c = at + vec2(0., size * (j as f32 * 0.62 - 0.85));
			let x = vec2(size * 0.84, 0.);
			inside.add(Shape::line(
				vec![c - x, c + vec2(0., size * 0.42), c + x],
				(
					(size * 0.18).max(1.3),
					mix(stops[3], C::WHITE, j as f32 * 0.3).gamma_multiply(alpha),
				),
			));
		}
	} else if n == 9 {
		for i in 1..=4 {
			inside.circle_stroke(
				at,
				size * 0.35 * i as f32,
				(1.5, C::WHITE.gamma_multiply(alpha * 0.6)),
			);
		}
	} else {
		for j in 0..6 {
			let path = (0..60)
				.map(|k| {
					let x = k as f32 / 59.;
					r.min
						+ r.size()
							* vec2(
								x,
								0.48 + 0.19 * (x * 6. + j as f32 * 0.23).sin() + j as f32 * 0.03,
							)
				})
				.collect();
			inside.add(Shape::line(
				path,
				(1.5, C::WHITE.gamma_multiply(alpha * 0.54)),
			));
		}
	}
}
fn arcade(ui: &Ui, r: Rect, t: f32, alpha: f32, sky: bool, pal: [C; 4]) {
	let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
	// When the call already shows the skyline, continue its perspective floor.
	let r = if !sky && crate::scene::has_cover() {
		r.with_min_y(r.top() - r.height() * 0.86)
	} else {
		r
	};
	let horizon = r.top() + r.height() * if sky { 0.73 } else { 0.46 };
	let center = pos2(r.left() + r.width() * 0.73, horizon);
	let radius = (r.height() * if sky { 0.55 } else { 0.32 }).min(r.width() * 0.22);
	let night = C::from_rgb(20, 7, 50);
	let layer = grid(r, 48, 20, |x, y| {
		let dx = r.width() * (x - 0.73) / radius;
		let dy = (r.height() * y + r.top() - horizon) / radius;
		let h = (1. - (dx * dx + dy * dy).sqrt() / 2.65).clamp(0., 1.);
		let c = if dy < 0. {
			mix(mix(night, pal[1], 0.2), pal[2], 0.76 * h + 0.12)
		} else {
			mix(night, pal[1], 0.36 / (1. + dy * 5.))
		};
		c.gamma_multiply(alpha)
	});
	p.add(layer);
	// Symmetric, illuminated game-controller chevrons above a neon grid.
	for j in 0..3 {
		let k = j as f32;
		let a = center - vec2(0., radius * (0.95 - k * 0.26));
		let v = vec2(radius * 0.55, radius * 0.24);
		let points = [a - vec2(v.x, 0.), a + vec2(0., v.y), a + vec2(v.x, 0.)];
		for (w, brightness) in [(0.16, 0.16), (0.06, 0.96)] {
			p.add(Shape::line(
				points.to_vec(),
				(
					(w * radius).max(1.),
					mix(pal[3], pal[2], k * 0.46).gamma_multiply(alpha * brightness),
				),
			));
		}
	}
	// Skyline steps and a scrolling floor in perspective.
	for i in 0..64 {
		let x = i as f32 / 64.;
		let k = (x - 0.73).abs().min(0.22) * 4.;
		let h = (0.035 + k * 0.34 * (0.6 + 0.4 * (i as f32 * 42.85).sin())) * radius;
		let b = Rect::from_min_size(
			pos2(r.left() + x * r.width(), horizon - h),
			vec2(r.width() / 64. + 0.5, h),
		);
		p.rect_filled(b, 0, night.gamma_multiply(alpha));
		if h > 10. {
			p.hline(
				b.left()..=b.right(),
				b.top(),
				(1., pal[0].gamma_multiply(alpha * 0.5)),
			);
		}
	}
	for i in -28..=22 {
		let end = pos2(center.x + r.width() * i as f32 / 9., r.bottom());
		p.line_segment([center, end], (1., pal[1].gamma_multiply(alpha * 0.6)));
	}
	for i in 0..=11 {
		let d = ((i as f32 + (t * 0.85).fract()) / 12.).powf(2.4);
		p.hline(
			r.x_range(),
			horizon + (r.bottom() - horizon) * d,
			(1., mix(pal[2], pal[0], d).gamma_multiply(alpha * 0.78)),
		);
	}
}
pub(super) fn art(ui: &Ui, r: Rect, n: u8, sky: bool, alpha: f32) {
	if !r.is_positive() || !ui.is_rect_visible(r) || alpha <= 0. {
		return;
	}
	let pal = colors();
	let t = phase(ui);
	let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
	if n == 8 {
		arcade(ui, r, t, alpha, sky, pal);
		return;
	}
	let dir = get().direction;
	let field = grid(r, 48, 28, |x, y| {
		let u = coordinate(x, y, dir);
		let v = (1.1 * x + 1.6 * y + t * 0.42).sin();
		let w = (x * 4.4 - t * 0.31 - y * 2.).cos();
		let z = if n == 7 {
			(0.05
				+ 0.78 * u
				+ 0.16 * (5. * y + t * 0.49 - 1.7 * x).sin()
				+ 0.09 * (7. * u + 3. * y - t * 0.66).cos())
			.clamp(0., 1.)
		} else {
			0.5 + 0.48 * (u * 4.6 - 2.0 + 1.2 * v + 0.65 * w + t * 0.6).sin()
		};
		let c = at(pal, z);
		let falloff = if sky { x.min(0.5) } else { 0.44 };
		let a = 0.26 + 0.42 * falloff + 0.18 * (v + w);
		let col = if n == 7 {
			let highlight =
				(0.5 + 0.5 * (14. * y + 3. * (x * 5.7 - 0.5 * t).cos() + 0.38 * t).sin()).powi(3);
			mix(
				C::from_rgb(10, 7, 38),
				c,
				(a * 0.64 + 0.23 * highlight).clamp(0.10, 0.72),
			)
		} else {
			mix(c, C::WHITE, 0.34 + 0.16 * (v + w))
		};
		col.gamma_multiply(alpha)
	});
	p.add(field);
	if n == 9 {
		for i in 0..15 {
			let phi = i as f32 * 2.42;
			let c = r.min
				+ r.size()
					* vec2(
						0.54 + 0.49 * (phi + t * 0.23).cos(),
						0.53 + 0.5 * (phi * 0.63 - t * 0.34).sin(),
					);
			let size = (0.03 + 0.095 * phi.cos().abs()) * r.height().min(r.width());
			for j in 0..10 {
				let k = j as f32 / 10.;
				p.circle_filled(
					c + vec2(0., -size * 0.3 * k),
					size * (1. - 0.65 * k),
					mix(pal[i % 4], C::WHITE, k).gamma_multiply(0.09 * alpha),
				);
			}
			p.circle_stroke(c, size, (1.4, C::WHITE.gamma_multiply(alpha * 0.42)));
			p.circle_filled(
				c - vec2(0.28, 0.48) * size,
				size * 0.11,
				C::WHITE.gamma_multiply(alpha * 0.85),
			);
		}
	} else {
		let mut m = Mesh::default();
		let amp = if sky { 0.28 } else { 0.31 };
		for k in 0..=112 {
			let x = k as f32 / 112.;
			for j in 0..=24 {
				let y = j as f32 / 24.;
				let center = 0.49
					+ amp * (x * 6. - t * 0.52 + y * 1.5).sin()
					+ 0.16 * (x * 12. + t * 0.66 - y * 0.8).cos();
				let v = center + (y - 0.5) * 0.43;
				let c = at(
					pal,
					(0.72 * x + 0.28 * y + 0.13 * (x * 6. + t).sin()).clamp(0., 1.),
				);
				let shine = (0.5 + 0.5 * (x * 11. + t + y * 2.4).sin()).powi(5);
				let brightness = 0.24 + 0.55 * shine + 0.24 * (10. * y * PI).cos().abs().powi(10);
				let a = alpha * brightness * (PI * y).sin().max(0.).sqrt();
				m.colored_vertex(
					r.min + vec2(x * r.width(), v * r.height()),
					mix(c, C::WHITE, 0.13 * shine).gamma_multiply(a),
				);
				if k > 0 && j > 0 {
					let ix = k * 25 + j;
					m.add_triangle(ix - 26, ix - 25, ix);
					m.add_triangle(ix - 26, ix, ix - 1);
				}
			}
		}
		p.add(m);
	}
}
// Decorative geometry has a hard budget, even in a maximized high-DPI window.
pub(super) fn pattern(ui: &Ui, r: Rect) {
	let mode = get().pattern;
	if mode == 0 || !r.is_positive() {
		return;
	}
	let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
	let step = 36f32.max(r.width() / 44.).max(r.height() / 34.);
	let color = design::palette(ui).text_strong.gamma_multiply(0.13);
	let cols = (r.width() / step) as u32;
	let rows = (r.height() / step) as u32;
	if mode == 2 {
		for i in 0..=cols {
			p.vline(r.left() + step * i as f32, r.y_range(), (1., color));
		}
		for j in 0..=rows {
			p.hline(r.x_range(), r.top() + step * j as f32, (1., color));
		}
		return;
	}
	for i in 0..=cols {
		for j in 0..=rows {
			let c = r.min + vec2(i as f32 + 0.5 * (j % 2) as f32, j as f32) * step;
			match mode {
				1 => {
					p.circle_filled(c, 1.65, color);
				}
				3 => {
					p.line_segment([c - vec2(7., -7.), c + vec2(7., -7.)], (1.5, color));
				}
				_ => {
					p.circle_stroke(c, 5., (1., color));
				}
			}
		}
	}
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn range_checks() {
		sync(Spectrum {
			flow: 255,
			edge: 245,
			pattern: 12,
			..Default::default()
		});
		let s = get();
		assert_eq!((s.flow, s.edge, s.pattern), (100, 100, 4));
		sync(Spectrum::default());
	}
	#[test]
	fn palette_endpoints() {
		let c = colors();
		assert_eq!(at(c, -1.), c[0]);
		assert_eq!(at(c, 1.1), c[3]);
	}
	#[test]
	fn shape_is_bounded() {
		let r = Rect::from_min_size(pos2(0., 0.), vec2(220., 56.));
		assert!(
			r.expand(1.)
				.contains_rect(lacquer(r, 18., colors(), 0.93, 0.1).visual_bounding_rect())
		);
	}
}
