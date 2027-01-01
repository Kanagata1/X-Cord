//! Mio is drawn with parametric surfaces and an orthographic depth buffer.
//! Keep all geometry local. No graphics API or external model is required.
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Gesture {
	Wave,
	Wink,
	Nod,
	Dance,
	Smile,
}

impl Gesture {
	pub(super) fn duration(self) -> f32 {
		match self {
			Self::Wave => 2.15,
			Self::Wink => 1.15,
			Self::Nod => 1.4,
			Self::Dance => 3.2,
			Self::Smile => 1.65,
		}
	}
}

// Head, torso, face and hair have independent channels. A zero pose is also
// the still portrait used when motion is reduced.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) struct Pose {
	yaw: f32,
	pitch: f32,
	roll: f32,
	lift: f32,
	lean: f32,
	blink: [f32; 2],
	brow: f32,
	smile: f32,
	mouth: f32,
	sweep: f32,
	bounce: f32,
	wave: f32,
	wrist: f32,
}

fn smooth(x: f32) -> f32 {
	let t = x.clamp(0., 1.);
	t * t * (3. - 2. * t)
}

impl Pose {
	/// The dock uses a seamless 4.8-second loop of actual model poses.
	pub(super) fn dock(phase: f32) -> Self {
		let beat = TAU * phase;
		let blink = smooth(1. - (phase - 0.5).abs() * 23.);
		let wink = smooth(1. - (phase - 0.875).abs() * 9.);
		Self {
			yaw: 0.26 * beat.sin(),
			pitch: 0.105 * (2. * beat).cos(),
			roll: -0.15 * beat.sin() - 0.08 * wink,
			lean: 0.062 * beat.sin(),
			lift: 0.065 * (2. * beat).cos(),
			blink: [blink, blink.max(wink)],
			smile: wink,
			sweep: 0.085 * (beat - 0.5).sin(),
			bounce: 0.059 * (2. * beat - 0.54).cos(),
			..Default::default()
		}
	}
	pub(super) fn sample(
		t: f32,
		gaze: [f32; 2],
		drag: f32,
		talking: bool,
		reaction: Option<(Gesture, f32)>,
	) -> Self {
		let cycle = t.rem_euclid(7.7);
		let blink = [2.4, 5.84, 6.14]
			.into_iter()
			.map(|at| smooth(1. - (cycle - at).abs() / 0.145))
			.fold(0., f32::max);
		let mut p = Self {
			yaw: gaze[0],
			pitch: gaze[1],
			roll: 0.078 * (t * 1.35).sin() - 0.067 * gaze[0],
			lift: 0.044 * (t * 1.87).sin(),
			lean: 0.051 * (t * 1.1).sin(),
			blink: [blink; 2],
			brow: 0.008 * (t * 2.6).cos(),
			mouth: if talking {
				(0.52 + 0.33 * (t * 22.).sin() + 0.19 * (t * 11.5).cos()).max(0.)
			} else {
				0.
			},
			sweep: 0.079 * (t * 1.62).sin() + drag.clamp(-0.15, 0.15),
			bounce: 0.059 * (t * 2.05).sin(),
			..Default::default()
		};
		let Some((gesture, age)) = reaction else {
			return p;
		};
		let remaining = gesture.duration() - age;
		if age <= 0. || remaining <= 0. {
			return p;
		}
		let strength = smooth(age / 0.32) * smooth(remaining / 0.38);
		p.smile = strength;
		p.brow += 0.038 * strength;
		match gesture {
			Gesture::Wave => {
				p.wave = strength;
				p.wrist = 0.40 * (age * 12.).sin();
				p.roll += 0.11 * strength;
				p.lean -= 0.076 * strength;
				p.yaw *= 1. - 0.76 * strength;
				p.sweep += 0.095 * (age * 5.4).sin() * strength;
				p.mouth = p.mouth.max(0.62 * strength);
			}
			Gesture::Wink => {
				p.blink[1] = p.blink[1].max(smooth((strength - 0.33) * 1.8));
				p.blink[0] *= 1. - strength;
				p.roll -= 0.15 * strength;
				p.lean += 0.055 * strength;
				p.bounce += 0.10 * (age * 6.5).sin() * strength;
			}
			Gesture::Nod => {
				let nod = (0.5 - 0.5 * (age * 9.2).cos()) * strength;
				p.pitch += (0.25 - p.pitch.max(0.) * 0.8) * nod;
				p.lift -= 0.055 * nod;
				p.bounce -= 0.115 * (age * 9.2 - 0.8).sin() * strength;
				p.blink = [blink.max(nod * 0.94); 2];
			}
			Gesture::Dance => {
				let beat = age * 6.1;
				p.lean += 0.12 * beat.sin() * strength;
				p.roll -= 0.156 * (beat - 0.5).sin() * strength;
				p.lift += 0.084 * beat.cos().powi(2) * strength;
				p.yaw += 0.18 * beat.cos() * strength;
				p.sweep -= 0.17 * (beat - 0.85).sin() * strength;
				p.bounce += 0.105 * (beat * 2. - 0.5).cos() * strength;
				p.mouth = p.mouth.max(0.6 * strength);
			}
			Gesture::Smile => {
				p.blink = [blink.max(strength); 2];
				p.mouth = p.mouth.max(0.83 * strength);
				p.lift += 0.055 * strength;
				p.roll += 0.11 * strength;
				p.bounce += 0.105 * strength;
			}
		}
		p
	}
}
#[derive(Clone, Copy, Default)]
struct V(f32, f32, f32);
impl std::ops::Add for V {
	type Output = Self;
	fn add(self, b: Self) -> Self {
		Self(self.0 + b.0, self.1 + b.1, self.2 + b.2)
	}
}
impl std::ops::Sub for V {
	type Output = Self;
	fn sub(self, b: Self) -> Self {
		Self(self.0 - b.0, self.1 - b.1, self.2 - b.2)
	}
}
impl std::ops::Mul<f32> for V {
	type Output = Self;
	fn mul(self, b: f32) -> Self {
		Self(self.0 * b, self.1 * b, self.2 * b)
	}
}
impl V {
	fn unit(self) -> Self {
		self * (1. / self.dot(self).max(0.0000001).sqrt())
	}
	fn dot(self, b: V) -> f32 {
		self.0 * b.0 + self.1 * b.1 + self.2 * b.2
	}
	fn cross(self, b: V) -> Self {
		V(
			self.1 * b.2 - self.2 * b.1,
			self.2 * b.0 - self.0 * b.2,
			self.0 * b.1 - self.1 * b.0,
		)
	}
	fn to(self, b: V, t: f32) -> V {
		self + (b - self) * t.clamp(0., 1.)
	}
}
fn rgb(c: u32) -> V {
	V((c >> 16) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32)
}
fn curve(a: V, b: V, c: V, t: f32) -> V {
	a.to(b, t).to(b.to(c, t), t)
}
#[derive(Clone, Copy, Default)]
struct Vertex {
	pos: V,
	col: V,
}
struct Canvas {
	n: usize,
	depth: Vec<f32>,
	pixels: Vec<u8>,
	sy: f32,
	cy: f32,
	sx: f32,
	cx: f32,
	sz: f32,
	cz: f32,
	offset: V,
}
impl Canvas {
	fn transform(&mut self, yaw: f32, pitch: f32, roll: f32, offset: V) {
		(self.sy, self.cy) = yaw.sin_cos();
		(self.sx, self.cx) = pitch.sin_cos();
		(self.sz, self.cz) = roll.sin_cos();
		self.offset = offset;
	}
	fn rotate(&self, p: V) -> V {
		let x = p.0 * self.cy + p.2 * self.sy;
		let z = p.2 * self.cy - p.0 * self.sy;
		let y = p.1 * self.cx - z * self.sx;
		V(
			x * self.cz - y * self.sz,
			y * self.cz + x * self.sz,
			z * self.cx + p.1 * self.sx,
		)
	}
	fn vertex(&self, p: V, c: V) -> Vertex {
		let q = self.rotate(p) + self.offset;
		let s = self.n as f32;
		Vertex {
			pos: V((0.5 + q.0 * 0.35) * s, (0.533 - q.1 * 0.35) * s, q.2),
			col: c,
		}
	}
	fn triangle(&mut self, a: Vertex, b: Vertex, c: Vertex) {
		let u = b.pos - a.pos;
		let v = c.pos - a.pos;
		let det = u.0 * v.1 - v.0 * u.1;
		if det.abs() < 0.00001 {
			return;
		}
		let s = 1. / det;
		let x0 = a.pos.0.min(b.pos.0.min(c.pos.0)) as usize;
		let x1 = (a.pos.0.max(b.pos.0.max(c.pos.0)) as usize + 1).min(self.n);
		let y0 = a.pos.1.min(b.pos.1.min(c.pos.1)) as usize;
		let y1 = (a.pos.1.max(b.pos.1.max(c.pos.1)) as usize + 1).min(self.n);
		for y in y0..y1 {
			let py = y as f32 + 0.5 - a.pos.1;
			for x in x0..x1 {
				let px = x as f32 + 0.5 - a.pos.0;
				let f = (px * v.1 - py * v.0) * s;
				let g = (py * u.0 - px * u.1) * s;
				if f < -0.0001 || g < -0.0001 || f + g > 1.0001 {
					continue;
				}
				let i = y * self.n + x;
				let z = a.pos.2 + u.2 * f + v.2 * g;
				if z <= self.depth[i] {
					continue;
				}
				self.depth[i] = z;
				let col = a.col * (1. - f - g) + b.col * f + c.col * g;
				self.pixels[4 * i..4 * i + 4].copy_from_slice(&[
					col.0 as u8,
					col.1 as u8,
					col.2 as u8,
					255,
				]);
			}
		}
	}
	fn surface(&mut self, w: usize, h: usize, mesh: impl Fn(f32, f32) -> (V, V, V, f32)) {
		let mut prev = vec![Vertex::default(); w + 1];
		let mut last = Vertex::default();
		for j in 0..=h {
			let mut upper = Vertex::default();
			for (i, p) in prev.iter_mut().enumerate() {
				let (q, n, col, shine) = mesh(i as f32 / w as f32, j as f32 / h as f32);
				let d = self.rotate(n).unit();
				let l = d.dot(V(-0.41, 0.65, 0.64)).clamp(-1., 1.);
				let rim = (1. - d.2.abs()).max(0.).powi(3);
				let glow = V(116., 84., 142.) * rim * (0.6 + 0.35 * d.1);
				let spec = d.dot(V(-0.2, 0.46, 0.86)).max(0.).powi(19) * shine;
				let color = if shine < 0. {
					col
				} else {
					col * (0.74 + 0.18 * l + 0.12 * l.max(0.))
						+ glow
						+ V(255., 241., 239.) * spec
						+ V(10., 7., 24.) * (1. - l)
				};
				let point = self.vertex(q, color);
				if j > 0 && i > 0 {
					self.triangle(upper, *p, point);
					self.triangle(upper, point, last);
				}
				upper = *p;
				*p = point;
				last = point;
			}
		}
	}
	fn ball(&mut self, p: V, r: V, c: u32, shine: f32) {
		let color = rgb(c);
		let fine = self.n as f32 * r.0.max(r.1).max(r.2) > 40.;
		self.surface(
			if fine { 22 } else { 10 },
			if fine { 14 } else { 7 },
			|u, v| {
				let (y, h) = ((v - 0.5) * PI).sin_cos();
				let (x, z) = (TAU * u).sin_cos();
				(
					p + V(r.0 * x * h, r.1 * y, r.2 * z * h),
					V(x * h / r.0, y / r.1, z * h / r.2),
					color,
					shine,
				)
			},
		);
	}
	fn strand(
		&mut self,
		a: V,
		b: V,
		c: V,
		r: f32,
		end: f32,
		thick: f32,
		col: V,
		tip: V,
		shine: f32,
	) {
		let fine = self.n as f32 * r.max(end) > 16.;
		self.surface(
			if fine { 14 } else { 7 },
			if fine { 18 } else { 9 },
			|u, t| {
				let tangent = (b - a).to(c - b, t).unit();
				let width = (r + (end - r) * t)
					* (0.82 + 0.28 * (t * PI).sin())
					* (1. - (t * 2. - 1.).powi(10)).max(0.).sqrt();
				let (x, z) = (u * TAU).sin_cos();
				let right = V(-tangent.1, tangent.0, 0.).unit();
				let forward = right.cross(tangent);
				let norm = right * x + forward * (z / thick) + tangent * ((t * 2. - 1.) * 0.22);
				let pos = curve(a, b, c, t) + (right * x + forward * (z * thick)) * width;
				(pos, norm, col.to(tip, t * t), shine)
			},
		)
	}
	fn line(&mut self, a: V, b: V, c: V, r: f32, col: u32) {
		self.strand(a, b, c, r, r, 1., rgb(col), rgb(col), -1.);
	}
	// Arm follows the shoulder while the palm and the five fingers turn about
	// the wrist in camera space. The sleeve passes in front of the side locks.
	fn wave(&mut self, pose: Pose, trim: u32) {
		self.transform(0., 0., 0., V::default());
		let wrist = curve(
			V(0.32, -0.83, -0.32),
			V(0.86, -1.15, 0.84),
			V(0.96, -0.34, 0.8),
			pose.wave,
		);
		let elbow = curve(
			V(0.41, -0.94, -0.22),
			V(0.79, -1.23, 0.61),
			V(0.86, -0.97, 0.71),
			pose.wave,
		);
		self.strand(
			V(0.38 + pose.lean, -0.84, 0.04),
			elbow,
			wrist + V(0., 0.06, 0.),
			0.19,
			0.146,
			1.,
			rgb(0x584cc8),
			rgb(0x9586ff),
			0.11,
		);
		self.transform(0., 0., pose.wrist * pose.wave, wrist);
		self.ball(V(0., 0.118, 0.), V(0.14, 0.16, 0.082), 0xffe6d9, 0.04);
		for (dx, length) in [
			(-0.097, 0.158),
			(-0.034, 0.192),
			(0.034, 0.175),
			(0.097, 0.133),
		] {
			let end = V(dx * 1.58, 0.211 + length, 0.016);
			self.strand(
				V(dx, 0.14, 0.),
				V(dx * 1.21, 0.27, 0.005),
				end + V(0., 0.028, 0.),
				0.039,
				0.031,
				1.,
				rgb(0xffe6d9),
				rgb(0xffb9b2),
				0.035,
			);
			self.ball(end, V(0.03, 0.033, 0.032), 0xffc7ba, 0.03);
		}
		self.strand(
			V(-0.04, 0.04, 0.04),
			V(-0.143, 0.096, 0.09),
			V(-0.218, 0.221, 0.087),
			0.056,
			0.036,
			1.,
			rgb(0xffe4d6),
			rgb(0xffc1ac),
			0.04,
		);
		self.ball(
			V(-0.193, 0.193, 0.087),
			V(0.033, 0.038, 0.034),
			0xffcbbb,
			0.03,
		);
		self.ball(V(0., -0.008, 0.), V(0.151, 0.074, 0.145), 0x2d225e, 0.14);
		self.ball(V(0., 0.007, 0.058), V(0.142, 0.024, 0.105), trim, -1.);
	}

	fn character(&mut self, pose: Pose, skin: usize) {
		let (hair, tips, iris, trim) = match skin {
			1 => (0xffb6bb, 0xd54796, 0x743c9b, 0xff9159),
			2 => (0x344478, 0x19112e, 0x976f25, 0xffbf5b),
			_ => (0xeff4ff, 0x9371e8, 0x2758b2, 0x40f7ff),
		};
		let cap = hair;
		let hair = rgb(hair);
		let tips = rgb(tips);
		let dark = 0x221b45;
		self.transform(
			pose.yaw * 0.42,
			pose.pitch * 0.18,
			pose.roll * 0.31,
			V(pose.lean * 0.60, pose.lift * 0.65, 0.),
		);
		// Hoodie, two drawcords and enamel badge.
		self.ball(V(0., -0.86, -0.05), V(0.47, 0.41, 0.37), 0x5545c4, 0.16);
		self.ball(V(0., -0.63, -0.08), V(0.61, 0.22, 0.42), 0x8173fc, 0.2);
		for k in [-1., 1.] {
			self.ball(
				V(0.44 * k, -0.88, 0.04),
				V(0.17, 0.27, 0.24),
				0x6659df,
				0.18,
			);
			self.line(
				V(0.17 * k, -0.63, 0.32),
				V(0.2 * k, -0.76, 0.38),
				V(0.16 * k, -0.94, 0.36),
				0.015,
				0xffeee6,
			);
			self.ball(V(0.16 * k, -0.94, 0.36), V(0.025, 0.04, 0.025), trim, 0.3);
			self.strand(
				V(k * 0.50, -0.53, 0.1),
				V(k * 0.3, -0.7, 0.48),
				V(0., -0.68, 0.38),
				0.11,
				0.075,
				0.92,
				rgb(0xafa7ff),
				rgb(0x6047ed),
				0.12,
			);
		}
		self.ball(V(0., -0.86, 0.34), V(0.125, 0.125, 0.04), dark, 0.19);
		for k in [-1., 1.] {
			self.line(
				V(k * 0.065, -0.79, 0.39),
				V(0., -0.86, 0.405),
				V(-k * 0.065, -0.93, 0.39),
				0.019,
				if k > 0. { 0xfff5ff } else { trim },
			);
		}
		if pose.wave > 0.001 {
			self.wave(pose, trim);
		}
		self.transform(pose.yaw, pose.pitch, pose.roll, V(pose.lean, pose.lift, 0.));
		self.ball(V(0., 0.19, -0.16), V(0.85, 0.79, 0.75), cap, 0.24);
		let face = |x: f32, y: f32| {
			0.63 * (1. - (x / 0.75).powi(2) - ((y - 0.1) / 0.67).powi(2))
				.max(0.)
				.sqrt()
		};
		// Warm porcelain and blush, with a cast shadow under the fringe.
		self.surface(66, 46, |u, v| {
			let (y, h) = ((v - 0.5) * PI).sin_cos();
			let (x, z) = (TAU * u).sin_cos();
			let px = 0.75 * x * h;
			let py = 0.10 + 0.67 * y;
			let blush = (-((px.abs() - 0.44) * 6.0).powi(2) - ((py + 0.23) * 12.).powi(2)).exp();
			let c = rgb(0xffe6d9)
				.to(rgb(0xff7c9a), blush * (0.67 + 0.24 * pose.smile))
				.to(rgb(0xc95b74), ((py - 0.04) * 1.25).clamp(0., 0.64));
			(
				V(px, py, 0.63 * z * h),
				V(x * h * 0.5, y * 0.45 + 0.12, z * h + 0.4),
				c,
				0.048,
			)
		});
		let y = -0.068;
		for k in [-1., 1.] {
			let blink = pose.blink[usize::from(k > 0.)];
			let iris_x = pose.yaw * k * 0.074;
			let iris_y = -pose.pitch * 0.101;
			let eye = |x: f32, h: f32, d: f32| {
				let a = k * (0.308 + x);
				V(a, y + h, face(a, y + h) + d)
			};
			let height = 0.181 * (1. - blink);
			if blink < 0.90 {
				self.surface(40, 16, |u, v| {
					let a = TAU * u;
					let x = 0.161 * a.cos() * v;
					let h = height * a.sin() * v + x * 0.095;
					let pos = eye(x, h, 0.012 + 0.012 * (1. - v * v));
					let dist = (((x - iris_x) / 0.137).powi(2)
						+ ((h - 0.01 - iris_y) / 0.18).powi(2))
					.sqrt();
					let c = if dist > 1. {
						rgb(0xfffbff)
					} else if dist > 0.88 {
						rgb(0x261834)
					} else if dist < 0.45 {
						rgb(0x1b103e)
					} else {
						rgb(iris)
							.to(rgb(trim), (-h * 6. + 0.16).clamp(0., 1.))
							.to(rgb(0x211337), h * 6.)
					};
					(pos, V(0., 0., 1.), c, -1.)
				});
				if blink < 0.45 {
					for (dx, dy, r) in [
						(-0.06 * k, 0.072, 0.039),
						(0.035 * k, -0.078, 0.017),
						(0.082 * k, 0.005, 0.012),
					] {
						self.ball(
							eye(dx + iris_x, dy + iris_y, 0.029),
							V(r, r, 0.011),
							0xffffff,
							-1.,
						);
					}
				}
			}
			let lid = height * 0.94;
			self.surface(24, 2, |x, h| {
				let u = x * 2. - 1.;
				let sy = lid * (1. - u * u).max(0.).sqrt()
					+ 0.02 * u
					+ (0.032 + 0.045 * pose.smile) * blink * (1. - u * u);
				(
					eye(0.169 * u, sy + (h - 0.36) * (0.027 + 0.02 * x), 0.032),
					V(0., 0., 1.),
					rgb(0x251630),
					-1.,
				)
			});
			self.line(
				eye(0.14, 0.078 * (1. - blink), 0.032),
				eye(0.19, 0.03, 0.054),
				eye(0.224, 0.106, 0.026),
				0.017,
				0x251630,
			);
			self.line(
				eye(-0.12, 0.246 + pose.brow, 0.015),
				eye(-0.04, 0.3 + pose.brow, 0.05),
				eye(0.096, 0.268 + pose.brow, 0.016),
				0.014,
				0x664578,
			);
			for j in 0..3 {
				let x = k * (0.39 + j as f32 * 0.042);
				self.line(
					V(x - 0.01, -0.244, face(x - 0.01, -0.244) + 0.01),
					V(x, -0.223, face(x, -0.223) + 0.01),
					V(x + 0.01, -0.207, face(x + 0.01, -0.207) + 0.01),
					0.006,
					0xff93a2,
				);
			}
		}
		let lip = -0.315;
		let talk = pose.mouth;
		let wide = 0.085 + 0.04 * pose.smile;
		// Shape the lips directly on the face so the smile and speech share
		// a continuous contour, including at the most oblique viewing angles.
		self.surface(22, 8, |u, v| {
			let dx = 2. * u - 1.;
			let x = wide * dx;
			let arch = 1. - dx * dx;
			let upper =
				lip + 0.016 * pose.smile - (0.035 + 0.012 * pose.smile - 0.046 * talk) * arch;
			let y = upper - (0.019 + 0.10 * talk) * v * arch.sqrt();
			let tongue = smooth((v - 0.48 - dx * dx * 0.5) * 5.) * smooth(talk * 3.);
			let color = rgb(0x78264b).to(rgb(0xff8b9b), tongue);
			(V(x, y, face(x, y) + 0.011), V(0., 0., 1.), color, -1.)
		});
		self.ball(V(0., -0.19, 0.58), V(0.019, 0.014, 0.014), 0xffc7b1, 0.11);

		self.ball(V(0., 0.46, -0.02), V(0.82, 0.56, 0.64), cap, 0.095);
		for k in [-1., 1.] {
			let sway = pose.sweep * k + pose.bounce * 0.46;
			self.strand(
				V(0.67 * k, 0.52, -0.21),
				V(1.05 * k, 0.29, -0.5),
				V((0.93 + sway) * k, -0.88 + pose.bounce, -0.34),
				0.23,
				0.12,
				1.1,
				hair,
				tips,
				0.13,
			);
			self.strand(
				V(0.71 * k, 0.45, -0.2),
				V(0.7 * k, -0.6, -0.32),
				V((1.11 + sway * 0.79) * k, -0.70 + pose.bounce * 0.84, -0.20),
				0.22,
				0.012,
				0.71,
				hair,
				tips,
				0.12,
			);
			// Haptic ear cups with enamel inserts.
			self.strand(
				V(0.49 * k, 0.65, -0.10),
				V(0.68 * k, 0.93, -0.09),
				V(
					(0.76 + 0.08 * pose.smile) * k,
					1.23 + pose.bounce * 0.26,
					-0.04,
				),
				0.39,
				0.025,
				0.66,
				rgb(dark),
				rgb(0x7365b4),
				0.2,
			);
			self.strand(
				V(0.554 * k, 0.73, 0.078),
				V(0.7 * k, 0.97, 0.05),
				V(
					(0.744 + 0.068 * pose.smile) * k,
					1.145 + pose.bounce * 0.24,
					0.015,
				),
				0.195,
				0.006,
				0.46,
				rgb(trim),
				rgb(0xff9add),
				-1.,
			);
			self.ball(V(0.83 * k, 0.009, 0.), V(0.21, 0.342, 0.33), dark, 0.15);
			self.ball(V(0.9 * k, 0.013, 0.042), V(0.15, 0.318, 0.289), trim, 0.12);
			self.ball(
				V(0.943 * k, 0.01, 0.065),
				V(0.142, 0.274, 0.248),
				0x372d64,
				0.22,
			);
			for j in -1..=1 {
				let x = (0.948 + j as f32 * 0.049) * k;
				let h = if j == 0 { 0.106 } else { 0.06 };
				self.line(V(x, h, 0.304), V(x, 0., 0.34), V(x, -h, 0.304), 0.014, trim);
			}
			self.strand(
				V(0.49 * k, 0.72, 0.265),
				V(0.91 * k, 0.25, 0.24),
				V(
					0.657 * k + pose.sweep * 0.38,
					-0.655 + pose.bounce * 0.48,
					0.29,
				),
				0.195,
				0.07,
				0.94,
				hair,
				tips,
				0.12,
			);
			self.strand(
				V(0.54 * k, 0.54, 0.31),
				V(0.79 * k, -0.18, 0.31),
				V(
					0.528 * k + pose.sweep * 0.28,
					-0.504 + pose.bounce * 0.38,
					0.3,
				),
				0.15,
				0.018,
				0.76,
				hair,
				tips,
				0.16,
			);
			self.strand(
				V(0.09 * k, 0.955, 0.13),
				V(0.64 * k, 0.766, 0.558),
				V(0.716 * k, -0.017, 0.367),
				0.245,
				0.026,
				0.84,
				hair,
				hair.to(tips, 0.4),
				0.11,
			);
			self.strand(
				V(0.036 * k, 0.955, 0.205),
				V(0.39 * k, 0.57, 0.70),
				V(0.566 * k, 0.11, 0.449),
				0.25,
				0.013,
				0.71,
				hair,
				hair.to(tips, 0.29),
				0.11,
			);
		}
		self.strand(
			V(0.049, 0.94, 0.21),
			V(-0.54, 0.57, 0.731),
			V(-0.333, 0.107, 0.59),
			0.26,
			0.012,
			0.68,
			hair,
			hair.to(tips, 0.33),
			0.126,
		);
		self.strand(
			V(-0.02, 0.952, 0.23),
			V(0.38, 0.56, 0.805),
			V(0.185, 0.127, 0.641),
			0.26,
			0.029,
			0.59,
			hair,
			hair.to(tips, 0.34),
			0.1,
		);
		self.strand(
			V(-0.08, 0.93, 0.312),
			V(-0.16, 0.49, 0.839),
			V(
				-0.012 + pose.sweep * 0.18,
				0.033 + pose.bounce * 0.12,
				0.648,
			),
			0.211,
			0.005,
			0.55,
			hair,
			hair.to(tips, 0.27),
			0.135,
		);
		self.strand(
			V(-0.07, 0.915, 0.16),
			V(0.05, 1.286, 0.12),
			V(0.254 + pose.sweep * 0.32, 1.04 + pose.bounce * 0.72, 0.16),
			0.052,
			0.004,
			1.,
			hair,
			tips,
			0.1,
		);
		for k in [-1., 1.] {
			self.line(
				V(0.43, 0.36 + k * 0.083, 0.638),
				V(0.53, 0.36, 0.608),
				V(0.65, 0.36 - k * 0.083, 0.508),
				0.025,
				0xffc252,
			);
		}
		self.line(
			V(-0.948, -0.151, 0.309),
			V(-0.862, -0.438, 0.545),
			V(-0.328, -0.391, 0.638),
			0.026,
			dark,
		);
		self.ball(V(-0.32, -0.39, 0.639), V(0.108, 0.065, 0.069), dark, 0.21);
		self.ball(V(-0.302, -0.38, 0.699), V(0.046, 0.018, 0.019), trim, -1.);
	}
}

pub(super) fn render(n: usize, pose: Pose, skin: usize) -> Vec<u8> {
	let mut scene = Canvas {
		n,
		depth: vec![-10.; n * n],
		pixels: vec![0; n * n * 4],
		sy: 0.,
		cy: 1.,
		sx: 0.,
		cx: 1.,
		sz: 0.,
		cz: 1.,
		offset: V::default(),
	};
	scene.character(pose, skin);
	scene.pixels
}

#[cfg(test)]
mod tests {
	use super::*;
	const REACTIONS: [Gesture; 5] = [
		Gesture::Wave,
		Gesture::Wink,
		Gesture::Nod,
		Gesture::Dance,
		Gesture::Smile,
	];
	#[test]
	fn mio_has_a_transparent_silhouette_and_animated_expression() {
		let frame = |blink| {
			render(
				96,
				Pose {
					blink: [blink; 2],
					..Default::default()
				},
				0,
			)
		};
		let portrait = frame(0.);
		assert_eq!(portrait[3], 0);
		assert!(portrait.chunks_exact(4).filter(|p| p[3] == 255).count() > 3500);
		assert_ne!(portrait, frame(1.));
	}

	#[test]
	fn dock_turns_blinks_and_winks() {
		assert_ne!(
			render(80, Pose::dock(0.25), 0),
			render(80, Pose::dock(0.75), 0)
		);
		assert_eq!(Pose::dock(0.5).blink, [1.; 2]);
		assert_eq!(Pose::dock(0.875).blink, [0., 1.]);
	}
	#[test]
	fn gestures_fade_out_to_the_same_idle_frame() {
		let sample = |g| Pose::sample(1.34, [0.2, 0.12], -0.02, true, g);
		for g in REACTIONS {
			assert_eq!(sample(Some((g, 0.))), sample(None));
			assert_ne!(sample(Some((g, 0.35))), sample(None));
			assert_eq!(sample(Some((g, g.duration()))), sample(None));
		}
	}

	#[test]
	fn wink_closes_one_eye_and_wave_raises_the_hand() {
		let frame = |g| Pose::sample(0.61, [0.; 2], 0., false, Some((g, 0.61)));
		assert_eq!(frame(Gesture::Wink).blink, [0., 1.]);
		assert_eq!(frame(Gesture::Wave).wave, 1.);
		let frames = REACTIONS.map(|g| render(110, frame(g), 1));
		for (i, frame) in frames.iter().enumerate() {
			assert!(!frames[..i].contains(frame));
		}
	}

	#[test]
	fn raising_the_hand_does_not_clip_the_portrait() {
		for age in [0.03, 0.08, 0.115, 0.15, 0.24, 0.61, 1.98] {
			let pose = Pose::sample(age, [0.; 2], 0., false, Some((Gesture::Wave, age)));
			let image = render(128, pose, 0);
			for (i, pixel) in image.chunks_exact(4).enumerate() {
				if i % 128 == 0 || i % 128 == 127 || i / 128 == 0 || i / 128 == 127 {
					assert_eq!(pixel[3], 0, "portrait clipped at {age} s");
				}
			}
		}
	}
}
