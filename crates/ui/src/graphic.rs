//! Static, resolution-independent compositions. A single coloured mesh per surface.
use egui::{Color32 as C, Mesh, Rect, Ui, Vec2 as V, vec2 as v};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub(super) fn paint(ui: &Ui, r: Rect, n: u8, radius: u8, alpha: f32) {
	if !(1..=5).contains(&n)
		|| !r.is_positive()
		|| !r.is_finite()
		|| !ui.is_rect_visible(r)
		|| !alpha.is_finite()
		|| alpha <= 0.
	{
		return;
	}
	let opacity = alpha.min(1.);
	// The slot count is independent of window resizes and slider changes.
	let slot = egui::Id::unique(("graphic-wall", n, r.width() < 340., radius == 0));
	let key = (r, radius, opacity);
	type Entry = ((Rect, u8, f32), Arc<Mesh>);
	let mesh = match ui.data(|d| d.get_temp::<Entry>(slot)) {
		Some((old, mesh)) if old == key => mesh,
		_ => {
			let mesh = Arc::new(render(r, n, radius, opacity));
			ui.data_mut(|d| d.insert_temp(slot, (key, mesh.clone())));
			mesh
		}
	};
	ui.painter_at(r).add(mesh);
}

fn rgb(h: u32) -> C {
	C::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}
fn blend(a: C, b: C, t: f32) -> C {
	let c = std::array::from_fn::<_, 4, _>(|i| {
		(a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8
	});
	C::from_rgba_premultiplied(c[0], c[1], c[2], c[3])
}

type Point = (V, C);
struct Art {
	mesh: Mesh,
	size: V,
	radius: f32,
	hairline: f32,
}
impl Art {
	fn emit(&mut self, points: &[Point]) {
		if points.len() < 3 {
			return;
		}
		let base = self.mesh.vertices.len() as u32;
		for &(pos, c) in points {
			self.mesh.colored_vertex(pos.to_pos2(), c);
		}
		for i in 2..points.len() as u32 {
			self.mesh.add_triangle(base, base + i - 1, base + i);
		}
	}

	// Clip only polygons that touch an edge. Interpolate the colour as well
	// as the position, preserving gradients on the curved corners of tiles.
	fn quad(&mut self, points: [Point; 4]) {
		let mut min = points[0].0;
		let mut max = min;
		for &(pos, _) in &points[1..] {
			min = min.min(pos);
			max = max.max(pos);
		}
		let s = self.size;
		if max.x <= 0. || max.y <= 0. || min.x >= s.x || min.y >= s.y {
			return;
		}
		let margin = min.min(s - max);
		let edge = margin.x < 0. || margin.y < 0.;
		let rad = self.radius;
		let corner = rad > 0. && margin.x < rad && margin.y < rad;
		if !edge && !corner {
			self.emit(&points);
			return;
		}
		let mut poly = points.to_vec();
		let mut next = Vec::with_capacity(12);
		let mut trim = |normal: V, limit: f32| {
			let Some(&(mut p, mut c)) = poly.last() else {
				return;
			};
			let mut d = normal.dot(p) - limit;
			for &(q, e) in &poly {
				let b = normal.dot(q) - limit;
				if (b > 0.) != (d > 0.) {
					let t = d / (d - b);
					next.push((p + (q - p) * t, blend(c, e, t)));
				}
				if b <= 0. {
					next.push((q, e));
				}
				(p, c, d) = (q, e, b);
			}
			poly.clear();
			std::mem::swap(&mut poly, &mut next);
		};
		if edge {
			trim(-V::X, 0.);
			trim(V::X, s.x);
			trim(-V::Y, 0.);
			trim(V::Y, s.y);
		}
		if corner {
			for dx in [-1., 1.] {
				for dy in [-1., 1.] {
					let origin = v(
						if dx < 0. { rad } else { s.x - rad },
						if dy < 0. { rad } else { s.y - rad },
					);
					if (if dx < 0. {
						min.x >= origin.x
					} else {
						max.x <= origin.x
					}) || (if dy < 0. {
						min.y >= origin.y
					} else {
						max.y <= origin.y
					}) {
						continue;
					}
					for i in 0..6 {
						let angle = PI / 12. * (i as f32 + 0.5);
						let normal = v(dx * angle.cos(), dy * angle.sin());
						trim(normal, normal.dot(origin) + rad * (PI / 24.).cos());
					}
				}
			}
		}
		self.emit(&poly);
	}
	fn block(&mut self, a: V, b: V, c: C) {
		self.quad([(a, c), (v(b.x, a.y), c), (b, c), (v(a.x, b.y), c)]);
	}
	fn bar(&mut self, a: V, b: V, width: f32, c: C) {
		let normal = (b - a).normalized().rot90() * width.max(self.hairline) * 0.5;
		self.quad([
			(a + normal, c),
			(b + normal, c),
			(b - normal, c),
			(a - normal, c),
		]);
	}
	fn strip(&mut self, steps: usize, f: impl Fn(f32) -> [Point; 2]) {
		let mut prev = f(0.);
		for i in 1..=steps {
			let [p, q] = f(i as f32 / steps as f32);
			self.quad([prev[0], prev[1], q, p]);
			prev = [p, q];
		}
	}
	fn arc(&mut self, o: V, range: [f32; 2], inner: (f32, C), outer: (f32, C)) {
		let steps = ((range[1] - range[0]).abs() * outer.0.sqrt() * 1.08).clamp(12., 112.) as usize;
		self.strip(steps, |t| {
			let u = V::angled(range[0] + (range[1] - range[0]) * t);
			[(o + u * inner.0, inner.1), (o + u * outer.0, outer.1)]
		});
	}
}
const FULL: [f32; 2] = [0., TAU];
fn render(r: Rect, n: u8, radius: u8, alpha: f32) -> Mesh {
	// The artboard extends vertically in portrait and horizontally on calls.
	// Keep circles circular and the subject in the right-hand third.
	let scale = (r.width() / 1000.).min(r.height() / 378.);
	let size = r.size() / scale;
	let mut a = Art {
		mesh: Mesh::default(),
		hairline: (1. / scale).clamp(1., 4.),
		size,
		radius: (radius as f32).min(r.width() * 0.5).min(r.height() * 0.5) / scale,
	};
	let (left, right) = match n {
		1 => (0x1b1b20, 0x353238),
		2 => (0x0d1116, 0x22302f),
		3 => (0x51436f, 0x392659),
		4 => (0x0a1231, 0x212866),
		_ => (0xedece7, 0xfffcf4),
	};
	a.quad([
		(V::ZERO, rgb(left)),
		(v(size.x, 0.), rgb(right)),
		(size, rgb(right)),
		(v(0., size.y), rgb(left)),
	]);
	let center = v(size.x * 0.772, size.y * 0.5);
	match n {
		1 => poster(&mut a, center),
		2 => carbon(&mut a, center),
		3 => paper(&mut a, center),
		4 => glitch(&mut a, center),
		_ => porcelain(&mut a, center),
	}
	for p in &mut a.mesh.vertices {
		p.pos = r.clamp(r.min + p.pos.to_vec2() * scale);
		p.color = p.color.gamma_multiply(alpha);
	}
	a.mesh
}

fn poster(a: &mut Art, o: V) {
	let ink = rgb(0x211e24);
	let gold = rgb(0xffbc47);
	let cream = rgb(0xffefcf);
	let red = rgb(0xff614b);
	// Oversized cut forms on the same baseline as the diagonal letter strokes.
	let tilt = v(0.565, -0.825);
	let side = v(0.825, 0.565);
	let at = |x: f32, y: f32| o + side * x + tilt * y;
	a.arc(at(50., -42.), FULL, (86., gold), (226., rgb(0xffad39)));
	for i in 0..if a.hairline > 2. { 4 } else { 7 } {
		let r = 233. + i as f32 * 6.0f32.max(3. * a.hairline);
		a.arc(
			at(50., -42.),
			[0.27, 2.77],
			(r, gold),
			(r + a.hairline.max(2.), gold),
		);
	}
	a.bar(at(-160., -420.), at(-160., 442.), 24., cream);
	a.bar(at(-84., -401.), at(-84., 328.), 105., red);
	a.bar(at(-127., -403.), at(-127., 328.), 4., ink);
	a.bar(at(-6., -262.), at(-6., 318.), 28., red);
	a.arc(at(57., 50.), [-PI * 0.95, 0.26], (98., ink), (172., ink));
	a.arc(
		at(57., 50.),
		[-PI * 0.95, 0.26],
		(105., cream),
		(159., cream),
	);
	a.bar(at(39., -158.), at(39., 126.), 32., ink);
	a.bar(at(39., -158.), at(39., 126.), 16., gold);
	// Typesetter's registration crosses and a compact block of rules.
	for p in [o + v(-310., -136.), o + v(226., 139.)] {
		for axis in [V::X, V::Y] {
			a.bar(p - axis * 9., p + axis * 9., 2., cream);
		}
	}
	for i in 0..10 {
		let p = o + v(-319. + i as f32 * a.hairline.mul_add(1.5, 3.5), -104.);
		a.bar(
			p,
			p + v(0., if i % 3 == 0 { 28. } else { 17. }),
			if i % 4 == 0 { 3. } else { 1. },
			cream,
		);
	}
}

fn carbon(a: &mut Art, o: V) {
	let w = a.size.x;
	let h = a.size.y;
	let pitch = (w + h).max(1700.) / 58.;
	let wire = rgb(0x86aaa2).gamma_multiply(0.18);
	// Diamond weave with alternating bright and dark ribs.
	for i in -44..=32 {
		let x = o.x + pitch * i as f32;
		let span = v(h * 0.36, h * 0.5);
		let c = v(x, o.y);
		a.bar(c - span, c + span, pitch * 0.37, C::from_black_alpha(42));
		a.bar(c - span, c + span, 1.3, wire);
		let span = v(-span.x, span.y);
		a.bar(c - span, c + span, 1., wire);
	}
	// Parallel timing traces on an angled racetrack, bent only at the apex.
	let lime = rgb(0xc3ff50);
	for (offset, width, col) in [
		(-93., 2., wire),
		(-73., 1.5, lime),
		(-55., 12., rgb(0x6ba746)),
		(-13., 42., lime),
		(22., 6., lime),
		(37., 3., lime),
		(73., 27., rgb(0x3e5551)),
		(104., 2., wire),
	] {
		let p = o + v(offset, -37.);
		let at = |y: f32| {
			p + v(
				if y < 0. {
					-0.33 * y
				} else {
					-(0.89f32).min(680. / h) * y
				},
				y,
			)
		};
		let points = [at(-h * 0.55), at(0.), at(h * 0.65)];
		let shift = v(f32::max(width, a.hairline) * 0.5, 0.);
		for pair in points.windows(2) {
			let [p, q] = [pair[0], pair[1]];
			a.quad([
				(p - shift, col),
				(p + shift, col),
				(q + shift, col),
				(q - shift, col),
			]);
		}
	}
	for i in 0..14 {
		let p = o + v(87. - i as f32 * 12., 143.);
		a.bar(p, p + v(15., -20.), 5., if i < 8 { lime } else { wire });
	}
	for i in 0..8 {
		let p = o + v(-224. + i as f32 * 11., -87.);
		a.bar(p, p + v(0., if i % 3 == 0 { 20. } else { 10. }), 2., lime);
	}
}

fn paper(a: &mut Art, o: V) {
	// Layer each cut edge over a wide soft penumbra, a narrow contact shadow
	// and a bevel. Vary the contours to avoid mechanical concentric rings.
	let colors = [0x67508f, 0x8062a6, 0xa182c0, 0xc0a1da, 0xe3cded, 0xbaa0d5];
	let h = a.size.y;
	let w = a.size.x;
	for (i, col) in colors.into_iter().enumerate() {
		let n = i as f32;
		let contour = |n: f32, t: f32| {
			let y = h * t;
			let u = (y - o.y) / 88.;
			let cut = ((u * 15.3 + n * 5.2).sin() + (u * 23.4 + n * 3.1).cos()) * 1.35;
			let x = o.x - 240.
				+ n * 89.
				+ (u * 1.05 + n * 0.52).sin() * 67.
				+ (u * 1.91 - n * 0.42).cos() * 21.
				+ (u * 17.).clamp(-112., 112.)
				+ cut;
			v(x, y)
		};
		let edge = |t| contour(n, t);
		let face = |t: f32| blend(rgb(col), rgb(0x453769), 0.15 * t);
		let shade = rgb(0x200f3d);
		let start = shade.gamma_multiply(0.44);
		let end = shade.gamma_multiply(0.70);
		for (x0, x1, c0, c1) in [(-55., -9., C::TRANSPARENT, start), (-9., 0., start, end)] {
			a.strip(96, |t| {
				let p = edge(t);
				[(p + v(x0, 0.), c0), (p + v(x1, 0.), c1)]
			});
		}
		a.strip(96, |t| {
			let p = edge(t);
			[
				(p, blend(face(t), C::WHITE, 0.65)),
				(p + v(2.6, 0.), face(t)),
			]
		});
		a.strip(96, |t| {
			let p = edge(t);
			[
				(p + v(2.6, 0.), face(t)),
				(
					if i + 1 == colors.len() {
						v(w.max(p.x + 2.6), p.y)
					} else {
						contour(n + 1., t)
					},
					face(t),
				),
			]
		});
	}
}

fn glitch(a: &mut Art, o: V) {
	const COLORS: [u32; 5] = [0xff337e, 0x21ddef, 0x5452e4, 0xa732bb, 0x263eaa];
	let px = 8.;
	let mut seed = 0x304598a1u32;
	let mut next = |bound: u32| {
		seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
		((seed >> 8) % bound) as i32
	};
	// Broken runs of scanlines and a split-channel pixel monogram.
	for i in -48..=48 {
		let x = next(62) - 27;
		let w = next(21) + 1;
		let p = o + v(x as f32, i as f32) * px;
		let c = rgb(COLORS[next(5) as usize]);
		a.block(
			p,
			p + v(w as f32 * px, if i % 3 == 0 { px * 2. } else { px }),
			c.gamma_multiply(0.72),
		);
		if i % 2 == 0 {
			let q = p - v((next(20) + 3) as f32 * px, 0.);
			a.block(q, q + v((next(10) + 1) as f32 * px, 2.), c);
		}
	}
	for i in -19_i32..=19 {
		let offset = if i % 7 == 0 {
			next(18) - 8
		} else if i % 5 == 1 {
			3
		} else {
			0
		};
		let y = i as f32 * px;
		let dx = i.abs() * 4 / 5;
		for (x, c) in [(-4, 0xff216c), (4, 0x22dff7), (0, 0xedf7fe)] {
			for sign in [-1, 1] {
				let p = o + v((sign * dx + x + offset - 4) as f32 * px, y);
				a.block(p, p + v(px * 8., px), rgb(c));
			}
		}
		if i % 8 == 0 || i == 10 {
			let p = o + v(-266., y);
			a.block(p, p + v(526., px * 0.65), rgb(0x0d1449));
		}
	}
	for row in 0..5 {
		for col in 0..7 {
			let p = o + v(-307. + col as f32 * 14., -153. + row as f32 * 14.);
			a.block(p, p + V::splat(4.), rgb(0x2adfed));
		}
	}
}

fn porcelain(a: &mut Art, o: V) {
	let peach = rgb(0xff9f82);
	let cream = rgb(0xfffaf0);
	let mint = rgb(0x93d4c2);
	let shadow = rgb(0x594946);
	// Fluted relief arches with a soft cast shadow, lit from above-left.
	for i in 0..4 {
		let r = 216. - i as f32 * 50.;
		let c = o + v(24., 80.);
		let face = if i % 2 == 0 { mint } else { rgb(0xb8e6d6) };
		let base = blend(face, rgb(0x33786e), 0.34);
		let cap = blend(face, cream, 0.58);
		let start = -PI;
		for (offset, inner, outer, ci, co) in [
			(
				v(7., 10.),
				r - 33.,
				r + 18.,
				shadow.gamma_multiply(0.34),
				C::TRANSPARENT,
			),
			(v(4., 6.), r - 34., r, base, base),
			(V::ZERO, r - 36., r - 30., base, face),
			(V::ZERO, r - 30., r - 5., face, cap),
			(V::ZERO, r - 5., r, cap, cream),
		] {
			a.arc(c + offset, [start, 0.], (inner, ci), (outer, co));
			for sign in [-1., 1.] {
				let p = c + offset + v(inner * sign, 0.);
				let q = c + offset + v(outer * sign, 0.);
				let dy = v(0., 172.);
				a.quad([(p, ci), (q, co), (q + dy, co), (p + dy, ci)]);
			}
		}
	}
	for (p, r, tint) in [
		(o + v(-169., 50.), 112., peach),
		(o + v(185., -159.), 53., cream),
	] {
		a.arc(
			p + v(15., 25.),
			FULL,
			(0., shadow.gamma_multiply(0.40)),
			(r * 1.36, C::TRANSPARENT),
		);
		a.arc(
			p + v(4., 8.),
			FULL,
			(0., tint),
			(r, blend(tint, shadow, 0.27)),
		);
		a.strip(64, |t| {
			let y = t * 2. - 1.;
			let x = (1. - y * y).max(0.).sqrt();
			let c = blend(blend(tint, cream, 0.69), tint, t);
			[
				(p + v(-x, y) * r, c),
				(p + v(x, y) * r, blend(c, shadow, 0.065)),
			]
		});
		a.arc(p, [-PI, -0.35], (r - 2., cream), (r, cream));
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn meshes_are_bounded_in_thumbnails_banners_and_chats() {
		for size in [v(112., 64.), v(1250., 148.), v(860., 768.), v(318., 672.)] {
			let rect = Rect::from_min_size(egui::pos2(113., -26.), size);
			let radius = 17;
			let inner = rect.shrink(radius as f32);
			for n in 1..=5 {
				let mesh = render(rect, n, radius, 0.5);
				assert!(mesh.is_valid() && !mesh.is_empty());
				assert!(mesh.vertices.len() < 15_000);
				for node in &mesh.vertices {
					assert!(rect.contains(node.pos));
					assert!(inner.distance_to_pos(node.pos) <= radius as f32 + 0.01);
					assert!(node.color.a() <= 128);
				}
			}
		}
	}
	#[test]
	fn illustrations_leave_a_quiet_column_for_the_chat() {
		let rect = Rect::from_min_size(egui::Pos2::ZERO, v(1000., 640.));
		for n in 1..=5 {
			let mesh = render(rect, n, 0, 1.);
			let mut left = Vec::new();
			for node in &mesh.vertices {
				if node.pos.x < 285. && node.color.a() > 120 {
					left.push(node.color);
				}
			}
			assert!(!left.is_empty());
			for c in left {
				let light = u16::from(c.r()) + u16::from(c.g()) + u16::from(c.b());
				assert!(if n == 5 { light > 640 } else { light < 305 });
			}
		}
	}
}
