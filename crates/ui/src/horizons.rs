//! Procedural wallpapers for conversations. Each scene is one untextured mesh.
//! Geometry is bounded by the illustration, independent of desktop resolution.
//! Four abstract motion studies. Small previews and screen sharing remain static.
use super::{design::mix, motion, spectrum};
use egui::{Color32 as C, Mesh, Rect, Ui, Vec2 as V, vec2 as v};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

const WHITE: C = C::WHITE;
const CLEAR: C = C::TRANSPARENT;
fn rgb(n: u32) -> C {
	C::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
fn alpha(c: C, k: f32) -> C {
	c.gamma_multiply(k.clamp(0., 1.))
}
fn noise(seed: usize) -> f32 {
	let mut x = (seed as u32).wrapping_add(0xb5297a4d);
	x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
	x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
	((x ^ (x >> 16)) >> 8) as f32 / 16777216.
}
// UI time in seconds is deliberately independent of the frame rate.
pub(super) fn paint(ui: &Ui, r: Rect, n: u8, alpha: f32, kind: u8) {
	if !r.is_positive() || !ui.is_rect_visible(r) || alpha <= 0. || !(10..=13).contains(&n) {
		return;
	}
	let speed = spectrum::get().flow;
	let active = kind != 2 && speed != 0 && !motion::reduced(ui.ctx()) && motion::visible_window(ui.ctx());
	let t = if active {
		motion::background_frame(ui.ctx(), 33);
		let frame = ((ui.input(|i| i.time) % 100000.) * 30.).floor();
		frame as f32 * speed as f32 * 0.0006
	} else {
		0.
	};
	let small = kind == 2;
	let view = View {
		w: r.width(),
		h: r.height(),
		t,
		small,
		wide: kind == 1,
		lower: kind == 3,
		tint: if small {
			super::collection::default_colors(n)
		} else {
			spectrum::colors()
		},
	};
	let radius = if small {
		12.
	} else if kind == 1 {
		super::scene::state()[7] as f32
	} else {
		0.
	};
	// Reuse geometry between wallpaper ticks, even on high-refresh displays.
	// Keep one entry per surface, not one per frame or scroll position.
	let slot = egui::Id::unique(("horizons", kind, small.then_some((n, alpha < 0.5))));
	let key = (n, r, radius, alpha, t, view.tint);
	type Frame = ((u8, Rect, f32, f32, f32, [C; 4]), Arc<Mesh>);
	let cached = ui.data(|d| d.get_temp::<Frame>(slot));
	let mesh = match cached {
		Some((old_key, m)) if old_key == key => m,
		_ => {
			let m = Arc::new(render(view, n, r, radius, alpha));
			ui.data_mut(|d| d.insert_temp(slot, (key, m.clone())));
			m
		}
	};
	ui.painter()
		.with_clip_rect(ui.clip_rect().intersect(r))
		.add(mesh);
}

#[derive(Clone, Copy)]
struct View {
	w: f32,
	h: f32,
	t: f32,
	small: bool,
	wide: bool,
	lower: bool,
	tint: [C; 4],
}
impl View {
	fn point(self, x: f32, y: f32) -> V {
		v(self.w * x, self.h * y)
	}
	fn scale(self) -> f32 {
		self.h.min(self.w * 0.76)
	}
	fn detail(self, lo: usize, hi: usize) -> usize {
		if self.small { lo } else { hi }
	}
	fn focus(self) -> f32 {
		if self.small { 0.61 } else { 0.735 }
	}
}

fn render(s: View, scene: u8, r: Rect, radius: f32, opacity: f32) -> Mesh {
	let mut a = Art(Mesh::default());
	a.0.vertices.reserve(s.detail(5200, 23200));
	a.0.indices.reserve(s.detail(19000, 104000));
	match scene {
		10 => equalizer(&mut a, s),
		11 => pleats(&mut a, s),
		12 => contour(&mut a, s),
		_ => prism(&mut a, s),
	}
	let radius = radius.min(s.w * 0.5).min(s.h * 0.5);
	let center = r.center();
	let bounds = r.shrink(radius);
	// Fit the mesh to the rounded thumbnail or banner without a stencil pass.
	for node in &mut a.0.vertices {
		node.pos += r.min.to_vec2();
		if radius > 0. {
			let p = node.pos;
			if (p.x - center.x).abs() > bounds.width() * 0.5
				&& (p.y - center.y).abs() > bounds.height() * 0.5
			{
				let q = bounds.clamp(p);
				let d = p - q;
				if d.length_sq() > radius * radius {
					node.pos = q + d.normalized() * radius;
				}
			}
		}
		if opacity < 1. {
			node.color = alpha(node.color, opacity);
		}
	}
	a.0
}

struct Art(Mesh);
impl Art {
	fn vertex(&mut self, p: V, c: C) {
		self.0.colored_vertex(p.to_pos2(), c);
	}
	fn grid(&mut self, nx: usize, ny: usize, mut f: impl FnMut(f32, f32) -> (V, C)) {
		let stride = nx as u32 + 1;
		for j in 0..=ny {
			for i in 0..=nx {
				let (p, c) = f(i as f32 / nx as f32, j as f32 / ny as f32);
				let k = self.0.vertices.len() as u32;
				self.vertex(p, c);
				if i * j > 0 {
					self.0.add_triangle(k - stride - 1, k - stride, k);
					self.0.add_triangle(k - stride - 1, k, k - 1);
				}
			}
		}
	}
	fn field(&mut self, s: View, f: impl Fn(f32, f32) -> C) {
		self.grid(s.detail(16, 44), s.detail(9, 24), |x, y| {
			(s.point(x, y), f(x, y))
		});
	}
	fn line(&mut self, p: V, q: V, size: f32, c: C) {
		let d = q - p;
		let perp = v(-d.y, d.x).normalized() * size.max(0.65) * 0.5;
		self.grid(1, 1, |x, y| (p + d * x + perp * (2. * y - 1.), c));
	}
	fn oval(&mut self, p: V, r: V, n: usize, center: C, rim: C) {
		let k = self.0.vertices.len() as u32;
		self.vertex(p, center);
		for j in 0..n {
			self.vertex(p + r * V::angled(TAU * j as f32 / n as f32), rim);
			self.0
				.add_triangle(k, k + (1 + j) as u32, k + (1 + (j + 1) % n) as u32);
		}
	}
	fn glow(&mut self, p: V, size: f32, c: C) {
		self.oval(p, V::splat(size), 22, c, CLEAR);
	}
	fn streak(&mut self, p: V, w: f32, h: f32, c: C) {
		self.oval(p, v(w, h.max(0.45)), 4, c, CLEAR);
	}
}

// A soft edge on each side of a polyline keeps subpixel highlights clean.
fn thread(a: &mut Art, steps: usize, width: f32, mut sample: impl FnMut(f32) -> (V, C)) {
	let mut prev = sample(0.);
	let mut cur = prev;
	for i in 0..=steps {
		let next = sample((i + 1).min(steps) as f32 / steps as f32);
		let d = next.0 - prev.0;
		let normal = v(-d.y, d.x).normalized();
		let k = a.0.vertices.len() as u32;
		let inside = (width * 0.5 - 0.45).max(0.03);
		for (off, col) in [
			(-inside - 0.88, CLEAR),
			(-inside, cur.1),
			(inside, cur.1),
			(inside + 0.88, CLEAR),
		] {
			a.vertex(cur.0 + normal * off, col);
		}
		if i > 0 {
			for j in k..k + 3 {
				a.0.add_triangle(j - 4, j - 3, j);
				a.0.add_triangle(j - 3, j, j + 1);
			}
		}
		prev = cur;
		cur = next;
	}
}

fn bell(x: f32) -> f32 {
	1. / (1. + x * x)
}

fn equalizer(a: &mut Art, s: View) {
	let t = s.t;
	let base = rgb(0x090720);
	let pink = mix(rgb(0xff47ad), s.tint[2], 0.42);
	let blue = mix(rgb(0x4d39ed), s.tint[1], 0.44);
	let cyan = mix(rgb(0x32f4ff), s.tint[0], 0.42);
	let color = |x: f32| {
		let phase = 0.5 + 0.49 * (x * 6.4 - t * 0.24).sin();
		mix(
			mix(pink, blue, phase),
			cyan,
			(1. - phase) * bell((x - 0.87) * 5.),
		)
	};
	let mid = |x: f32, z: f32| {
		let center = if s.wide {
			0.70
		} else if s.lower {
			0.39
		} else {
			0.54
		};
		center
			+ (z - 0.52) * 0.27
			+ (x * 6.7 + z * 2.7 - t * 0.43).cos() * 0.10
			+ (x * 14.1 + z * 3. + t * 0.34).cos() * 0.038
	};
	a.field(s, |x, y| {
		let ribbon = bell((y - mid(x, 0.5) + 0.085) * 6.);
		mix(
			base,
			color(x),
			ribbon * (0.12 + 0.36 * bell(4. * (x - s.focus()))),
		)
	});
	let count = if s.small {
		(s.w / 3.).clamp(34., 86.) as usize
	} else {
		(s.w / 7.).clamp(72., 142.) as usize
	};
	let dx = s.w / count as f32;
	for layer in 0..3 {
		let z = layer as f32 * 0.5;
		let width = (0.24 + z * 0.43) * dx;
		for i in 0..count {
			let x = (i as f32 + 0.29 + z * 0.29) / count as f32;
			let col = color(x + 0.27 * (1. - z));
			let beat =
				(x * 29. + t * 1.50 + z * 5.).sin() * 0.44 + (x * 58. - t * 1.81).cos() * 0.14;
			let pulse = 0.56 + 0.32 * (x * 14.2 - t * 0.86 + z * 3.1).cos() + 0.12 * beat;
			let h = (0.026 + (pulse + 0.091 * noise(i + layer * 193)) * (0.23 + 0.10 * z)) * s.h;
			let p = s.point(x, mid(x, z));
			let peak = p - v(0., h);
			let shine = mix(col, WHITE, 0.18 + z * 0.24);
			let opacity = 0.32 + 0.60 * z;
			let dark = mix(base, col, 0.36);
			// Shallow mirrored extension beneath each channel.
			a.grid(1, 1, |u, f| {
				(
					p + v((u - 0.5) * width, f * h * 0.60),
					alpha(col, opacity * 0.55 * (1. - f)),
				)
			});
			a.grid(3, 1, |u, f| {
				let level = if u < 0.25 {
					0.35
				} else if u < 0.5 {
					1.
				} else if u < 0.9 {
					0.77
				} else {
					0.30
				};
				(
					peak + v((u - 0.5) * width, f * h),
					alpha(mix(dark, if f == 0. { shine } else { col }, level), opacity),
				)
			});
			a.oval(
				peak,
				v(width * 0.50, width * 0.47),
				s.detail(6, 10),
				alpha(WHITE, opacity),
				alpha(shine, opacity),
			);
			if layer == 2 {
				a.glow(peak, width * 2.6, alpha(shine, pulse * 0.47));
				if i % 7 == 2 {
					a.streak(peak, width * 3.9, 1.3, alpha(WHITE, pulse * 0.56));
				}
			}
		}
	}
}

fn pleats(a: &mut Art, s: View) {
	let base = rgb(0x190b26);
	let gold = mix(rgb(0xffce82), s.tint[0], 0.22);
	let wine = mix(rgb(0x9e275e), s.tint[2], 0.30);
	let coral = mix(rgb(0xff7573), s.tint[1], 0.27);
	let t = s.t * 0.42;
	a.field(s, |x, y| {
		mix(base, wine, 0.10 + 0.36 * bell((x + y * 0.80 - 0.83) * 5.))
	});
	for i in 0..4 {
		let z = i as f32;
		let path = |x: f32, offset: f32| {
			let wave = (x * 5.7 + z * 0.84 + t * 0.76).sin();
			let y = 0.20 + 0.305 * z - x * 0.58
				+ 0.20 * wave
				+ 0.083 * (x * 10. - t + z * 1.3).sin()
				+ if s.lower {
					-0.12
				} else if s.wide {
					0.12
				} else {
					0.
				};
			let width = 0.19 + 0.13 * (wave + 1.) + 0.078 * (x * 4.3 - z * 2. + t * 0.26).sin();
			s.point(x, y + offset * width)
		};
		let face = match i {
			0 => wine,
			1 => coral,
			2 => mix(wine, coral, 0.49),
			_ => mix(wine, s.tint[3], 0.21),
		};
		let n = s.detail(37, 103);
		a.grid(n, s.detail(16, 31), |x, f| {
			let b = 0.16 + 0.66 * bell((x - 0.59 - 0.23 * (z + t).cos()) * 4.);
			let fold = (f * PI * 7.7 + x * 3.1 + (t + z).cos() * 2.).cos();
			let ridge = (1. - f).powi(5);
			let highlight = bell((f - 0.15 - 0.07 * (x * 5. + z - t).sin()) * 7.);
			let pigment = mix(
				base,
				face,
				((0.08 + 0.11 * fold + 0.42 * highlight + 0.46 * ridge + 0.16 * (1. - f))
					* b
					* 1.4)
					.clamp(0., 1.),
			);
			let c = mix(pigment, gold, 0.36 * highlight * b * (0.51 + 0.49 * fold));
			(path(x, f), alpha(c, ((1. - f) * 5.).min(1.)))
		});
		let seam = |x: f32| 0.19 + 0.80 * bell((x - 0.54 - 0.40 * (z + t * 0.63).sin()) * 6.);
		thread(a, n, if s.small { 0.85 } else { 1.75 }, |x| {
			(path(x, 0.), alpha(gold, seam(x)))
		});
		thread(a, n, 0.88, |x| (path(x, 0.06), alpha(gold, 0.48 * seam(x))));
		if !s.small {
			for j in 0..65 {
				let x = (j as f32 + 0.1) / 65.;
				a.line(
					path(x, 0.029),
					path(x + 0.006, 0.029),
					0.94,
					alpha(gold, 0.61 * seam(x)),
				);
			}
		}
		let x = 0.52 + 0.41 * (z + t * 0.63).sin();
		let p = path(x, 0.);
		a.glow(p, s.scale() * 0.13, alpha(gold, 0.30));
		a.streak(p, s.w * 0.059, 1.6, alpha(WHITE, 0.78));
	}
}

fn contour(a: &mut Art, s: View) {
	let deep = rgb(0x041726);
	let teal = mix(rgb(0x19f7c7), s.tint[0], 0.34);
	let blue = mix(rgb(0x238bff), s.tint[2], 0.29);
	let t = s.t * 0.42;
	let center = s.point(
		s.focus() + 0.050 * t.sin(),
		if s.wide {
			0.6
		} else if s.lower {
			0.25
		} else {
			0.38
		},
	);
	let scale = v(s.w * (if s.wide { 0.72 } else { 1. }), s.h);
	a.field(s, |x, y| {
		let d = ((s.point(x, y) - center) / scale).length();
		let shade = 0.23 * bell((d - 0.31) * 8.) + 0.06 * x;
		mix(deep, mix(teal, blue, y), shade)
	});
	let n = s.detail(16, 42);
	let steps = s.detail(48, 108);
	for j in (0..n).rev() {
		let f = j as f32 / n as f32;
		let wave = 3.0 * f + t * 0.7;
		let track = |u: f32| {
			let theta = u * TAU;
			let d = 0.043 + 0.79 * f.powf(1.24);
			let a = theta * 3. + wave;
			let radial = d
				* (1.
					+ 0.19 * a.sin()
					+ 0.093 * (theta * 5. - wave).sin()
					+ 0.037 * (theta * 8. + t).cos());
			let p = V::angled(theta) * radial;
			let q = v(
				p.x + p.y * 0.41,
				p.y - 0.134 * p.x + 0.116 * (p.x * 6.2 + t).cos(),
			);
			center + scale * (q + v(-0.15 * f, 0.19 * f))
		};
		let color = |u: f32| {
			let slide = 0.5 + 0.5 * (TAU * u + t + f * 7.).sin();
			let color = mix(teal, blue, slide);
			let intensity = 0.23 + 0.48 * bell((f - 0.47 - 0.17 * (TAU * u * 2. + t).sin()) * 9.);
			alpha(
				color,
				if j % 6 == 1 {
					(intensity + 0.26).min(1.)
				} else {
					intensity
				},
			)
		};
		if j % 6 == 1 {
			thread(a, steps, if s.small { 3. } else { 8. }, |u| {
				(track(u), alpha(color(u), 0.10))
			});
			let p = track((t * 0.071 + f).fract());
			a.glow(p, s.scale() * 0.052, alpha(teal, 0.34));
			a.oval(p, V::splat(s.detail(1, 2) as f32), 8, WHITE, teal);
		}
		thread(
			a,
			steps,
			if s.small {
				0.77
			} else if j % 6 == 1 {
				1.88
			} else {
				1.05
			},
			|u| (track(u), color(u)),
		);
	}
}

fn prism(a: &mut Art, s: View) {
	let base = rgb(0x040d32);
	let aqua = mix(rgb(0x19e9dd), s.tint[0], 0.27);
	let cobalt = mix(rgb(0x223afa), s.tint[1], 0.25);
	let lilac = mix(rgb(0xad83ff), s.tint[2], 0.27);
	let t = s.t * 0.36 + if s.lower { 1.4 } else { 0. };
	let (nx, ny) = if s.wide { (7, 2) } else { (4, 4) };
	let node = |i: usize, j: usize| {
		let key = i * 7 + j;
		let phase = t + noise(key) * TAU;
		let fx = if i == 0 || i == nx {
			0.
		} else {
			0.64 * (noise(key + 85) - 0.5) + 0.085 * phase.cos()
		};
		let fy = if j == 0 || j == ny {
			0.
		} else {
			0.62 * (noise(key + 263) - 0.5) + 0.085 * phase.sin()
		};
		s.point((i as f32 + fx) / nx as f32, (j as f32 + fy) / ny as f32)
	};
	a.field(s, |x, y| {
		let d = x + 0.59 * y - 0.96 + 0.08 * t.sin();
		mix(base, cobalt, 0.44 * bell(d * 4.))
	});
	let mut facet = |p: V, q: V, r: V, key: usize| {
		let top = mix(
			cobalt,
			if key % 3 == 0 { lilac } else { aqua },
			noise(key + 721),
		);
		let phase = noise(key + 342) * TAU + t;
		let power = 0.47 + 0.32 * phase.sin() + 0.16 * noise(key + 931);
		let k = a.0.vertices.len() as u32;
		a.vertex(p, alpha(mix(top, WHITE, 0.35 * power), 0.38 + power * 0.51));
		a.vertex(q, alpha(mix(top, base, 0.81), 0.91));
		a.vertex(r, alpha(mix(top, cobalt, 0.47), 0.32 + 0.54 * noise(key)));
		a.0.add_triangle(k, k + 1, k + 2);
		// Narrow wedge of refracted light inside the face.
		let edge = |u: f32, f: f32| p + ((q - p) * u + (r - p) * (1. - u)) * f;
		a.grid(10, 4, |u, f| {
			let refraction = mix(aqua, lilac, u);
			let d = 0.25 + 0.20 * phase.cos() + 0.18 * u;
			let col = alpha(refraction, power * (1. - f).powi(2) * 0.63);
			(edge(u, d + 0.21 * f), col)
		});
		thread(a, 12, if s.small { 0.76 } else { 1.6 }, |u| {
			let strength = (PI * u).sin().max(0.);
			let color = mix(mix(aqua, lilac, u), WHITE, strength * 0.57);
			(edge(u, 1.), alpha(color, (0.2 + strength * 0.72) * power))
		});
		if key % 3 == 1 {
			let at = 0.51 + 0.33 * phase.sin();
			let pos = edge(at, 1.);
			a.glow(pos, s.scale() * 0.13, alpha(aqua, 0.42));
			a.streak(
				pos,
				s.scale() * 0.055,
				1.3,
				alpha(WHITE, 0.47 + 0.36 * power),
			);
			thread(a, 14, 0.98, |u| {
				(
					edge(u, 0.96),
					alpha(mix(lilac, aqua, u), 0.71 * bell((u - at) * 6.)),
				)
			});
		}
	};
	for i in 0..nx {
		for j in 0..ny {
			let key = 2 * (ny * i + j);
			let [p, q, r, d] = [
				node(i, j),
				node(i + 1, j),
				node(i + 1, j + 1),
				node(i, j + 1),
			];
			if noise(key) > 0.5 {
				facet(p, q, d, key);
				facet(r, d, q, key + 1);
			} else {
				facet(q, r, p, key);
				facet(d, p, r, key + 1);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn valid_bounded_wallpaper_mesh() {
		for scene in 10..=13 {
			for kind in 0..4 {
				let (w, h) = match kind {
					1 => (1350., 157.),
					2 => (148., 101.),
					_ => (860., 870.),
				};
				let s = View {
					w,
					h,
					t: 7.31,
					small: kind == 2,
					wide: kind == 1,
					lower: kind == 3,
					tint: [WHITE; 4],
				};
				let r = Rect::from_min_size(egui::pos2(87., 53.), v(w, h));
				let m = render(s, scene, r, 12., 0.85);
				assert!(m.vertices.iter().all(|v| v.pos.is_finite()));
				assert!(m.indices.iter().all(|i| (*i as usize) < m.vertices.len()));
				assert!(!m.indices.is_empty());
				assert!(m.vertices.len() < 28000, "{scene}, mode {kind}");
			}
		}
	}

	#[test]
	fn animation_changes_each_design_without_random_flicker() {
		let s = View {
			w: 460.,
			h: 360.,
			t: 0.,
			small: false,
			wide: false,
			lower: false,
			tint: [WHITE; 4],
		};
		let r = Rect::from_min_size(egui::Pos2::ZERO, v(s.w, s.h));
		for n in 10..=13 {
			let still = render(s, n, r, 0., 1.);
			let same = render(s, n, r, 0., 1.);
			let moved = render(View { t: 0.51, ..s }, n, r, 0., 1.);
			assert_eq!(still.vertices.len(), same.vertices.len());
			assert!(
				still
					.vertices
					.iter()
					.zip(&same.vertices)
					.all(|(a, b)| a.pos == b.pos && a.color == b.color)
			);
			assert!(
				still
					.vertices
					.iter()
					.zip(&moved.vertices)
					.any(|(a, b)| (a.pos - b.pos).length_sq() > 1.)
			);
		}
	}
}
