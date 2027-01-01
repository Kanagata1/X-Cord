//! Button materials. Geometry is paint-only: capture, focus and layout stay on the original Response.
use crate::design::{self, mix};
use egui::{Color32 as C, Mesh, Pos2, Rect, Response, Ui, Vec2, vec2};
use std::cell::Cell;

#[derive(Clone, Copy)]
struct Settings {
	material: u8,
	gloss: u8,
	icons: bool,
}
thread_local! {
	static SETTINGS:Cell<Settings>=const{Cell::new(Settings{material:0,gloss:70,icons:false})};
}

pub(super) fn sync(style: u8, gloss: u8, icons: bool) {
	SETTINGS.set(Settings {
		material: style.min(2),
		gloss: gloss.min(100),
		icons,
	});
}
pub(super) fn style() -> u8 {
	SETTINGS.get().material
}
pub(super) fn enabled() -> bool {
	style() != 0
}
pub(super) fn custom_icons() -> bool {
	SETTINGS.get().icons
}

fn smooth(t: f32) -> f32 {
	t * t * (3. - 2. * t)
}
fn press(response: &Response) -> f32 {
	if !response.enabled() || crate::motion::reduced(&response.ctx) {
		return 0.;
	}
	smooth(response.ctx.animate_bool_with_time(
		response.id.with("fluid-press"),
		response.is_pointer_button_down_on(),
		0.085,
	))
}
pub(super) fn glyph_rect(response: &Response, rect: Rect) -> Rect {
	if !enabled() {
		return rect;
	}
	let k = press(response);
	Rect::from_center_size(
		rect.center() + vec2(0., 0.85 * k),
		rect.size() * (1. - 0.085 * k),
	)
}

// A quarter-circle sampled once. Additional samples on long runs let the edge
// follow a pointer near the middle of a wide button, even at small radii.
const ARC: [(f32, f32); 9] = [
	(1., 0.),
	(0.98079, 0.19509),
	(0.92388, 0.38268),
	(0.83147, 0.55557),
	(0.707107, 0.707107),
	(0.55557, 0.83147),
	(0.38268, 0.92388),
	(0.19509, 0.98079),
	(0., 1.),
];
fn contour(r: Rect, rad: f32, mut emit: impl FnMut(Pos2, Vec2)) {
	let a = r.min + Vec2::splat(rad);
	let b = r.max - Vec2::splat(rad);
	let centers = [
		Pos2::new(b.x, b.y),
		Pos2::new(a.x, b.y),
		Pos2::new(a.x, a.y),
		Pos2::new(b.x, a.y),
	];
	let normals = [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y];
	for i in 0..4 {
		let j = (i + 1) % 4;
		let run = centers[j] - centers[i];
		let count = (run.length() / 10.).ceil().clamp(0., 24.) as usize;
		for &(x, y) in &ARC[..8] {
			let n = normals[i] * x + normals[j] * y;
			emit(centers[i] + n * rad, n);
		}
		let n = normals[j];
		for t in 0..count {
			emit(centers[i] + n * rad + run * (t as f32 / count as f32), n);
		}
	}
}

struct Face {
	liquid: bool,
	fill: C,
	accent: C,
	gloss: f32,
	hot: f32,
	down: f32,
	cursor: Vec2,
	focus: Option<C>,
	active: bool,
	light: bool,
	pixel: f32,
}
impl Face {
	fn mesh(&self, rect: Rect, radius: f32) -> Mesh {
		let mut mesh = Mesh::default();
		const LAYERS: u32 = 8;
		let short = rect.width().min(rect.height());
		let delta = self.down * short.min(48.) * 0.034;
		let rect = rect.shrink(delta).translate(vec2(0., self.down * 0.85));
		let half = rect.size() * 0.5;
		let center = rect.center();
		let max = half.x.min(half.y);
		let mut rad = radius.clamp(1f32.min(max), max);
		if self.liquid {
			rad += (max - rad) * (0.18 + self.hot * 0.57);
			rad *= 1. - self.down * 0.20;
		} else {
			rad = (rad * 0.73).max(max.min(2.));
		}
		// Keep the edge quiet in a toolbar. The fuller optical rim follows
		// the pointer and stays slightly raised on the current action.
		let emphasis = if self.active {
			0.42 + self.hot * 0.58
		} else {
			self.hot
		};
		let thick = (short
			* if self.liquid {
				0.065 + 0.036 * emphasis
			} else {
				0.055
			})
		.min(4.2)
		.min(rad * 0.93);
		let pixel = self.pixel;
		let focus_width = if self.focus.is_some() { 1.65 } else { 0. };
		let depth = if self.liquid { 1. } else { 0.33 };
		let gloss = self.gloss * depth * (0.25 + 0.75 * emphasis) * (1. - 0.43 * self.down);
		let highlight = if self.light {
			C::from_rgb(125, 155, 240)
		} else {
			C::from_rgb(190, 223, 255)
		};
		let cool = mix(self.accent, highlight, 0.45);
		let base = self.fill;
		let center_color = if self.active {
			base
		} else {
			mix(
				base,
				self.accent,
				(0.016 + self.hot * 0.135) * (1. - self.down * 0.7),
			)
		};
		let outline = if self.light {
			C::from_rgb(52, 57, 90)
		} else {
			C::from_rgb(202, 213, 244)
		};
		let edge = mix(base, outline, 0.075 + 0.21 * emphasis);
		let projected = self.cursor * half;
		let falloff = 1. / (max * max * 1.35);
		let lift = if self.liquid {
			self.hot * (1. - self.down) * short.min(42.) * 0.065
		} else {
			0.
		};
		let aa = 0.75 * pixel;
		let shadow = C::from_black_alpha(if self.light { 26 } else { 60 })
			.gamma_multiply(0.36 + 0.64 * emphasis);
		mesh.reserve_vertices(56 * LAYERS as usize + 1);
		mesh.reserve_triangles(56 * (2 * LAYERS as usize - 1));
		mesh.colored_vertex(center, center_color);
		contour(rect, rad, |point, n| {
			let v = point - center;
			let x = v.x / half.x;
			let y = v.y / half.y;
			let d2 = (v - projected).length_sq() * falloff;
			let glow = 1. / (1. + d2 * 2.7);
			let deform = lift * (glow - 0.18);
			let pt = point + n * deform;
			let sun = (-0.47 * n.x - 0.83 * n.y).max(0.);
			let bounce = (0.72 * n.x + 0.65 * n.y).max(0.);
			let strip = (1. - (x * 1.4 + y * 0.55).abs()).max(0.);
			let glint = (sun * sun * (0.39 + strip * 0.61) + 0.87 * glow * self.hot).min(1.);
			let rim = mix(edge, cool, gloss * (0.28 * bounce + 0.37 * glow * self.hot));
			let rim = mix(
				rim,
				C::WHITE,
				(0.035 * sun + gloss * (0.64 * glint + 0.12 * bounce)).min(1.),
			);
			let bevel = mix(
				base,
				cool,
				(0.012 + 0.39 * gloss) * (bounce * bounce + 0.7 * glow * self.hot).min(1.),
			);
			let peak = mix(bevel, C::WHITE, 0.32 * gloss * glint);
			let cap = mix(
				center_color,
				C::WHITE,
				(0.018 + gloss * 0.105) * (0.5 - 0.5 * y),
			);
			let cap = mix(cap, C::BLACK, (0.04 + 0.10 * self.down) * (0.5 + 0.5 * y));
			// Outer antialias, shadow, focus ring, polished rim, bevel, cap.
			let outer = pt + n * focus_width;
			let shift = vec2(0., 1.5 - self.down * 0.9);
			let boundary = self.focus.unwrap_or(edge);
			let diffuse = (if self.focus.is_some() {
				boundary
			} else {
				shadow
			})
			.gamma_multiply(if self.focus.is_some() { 0.65 } else { 1. });
			mesh.colored_vertex(outer + n * (aa + 2.) + shift, C::TRANSPARENT);
			mesh.colored_vertex(outer + n * aa, diffuse);
			mesh.colored_vertex(outer, boundary);
			mesh.colored_vertex(pt, rim);
			mesh.colored_vertex(pt - n * (0.95f32.min(thick * 0.42)), rim);
			mesh.colored_vertex(pt - n * (1.55f32.min(thick * 0.56)), peak);
			mesh.colored_vertex(pt - n * (thick * 0.78), bevel);
			mesh.colored_vertex(pt - n * thick, cap);
		});
		let last = mesh.vertices.len() as u32;
		for a in (1..last).step_by(LAYERS as usize) {
			let b = if a + LAYERS < last { a + LAYERS } else { 1 };
			for j in 0..LAYERS - 1 {
				mesh.add_triangle(a + j, b + j, a + j + 1);
				mesh.add_triangle(a + j + 1, b + j, b + j + 1);
			}
			mesh.add_triangle(0, a + LAYERS - 1, b + LAYERS - 1);
		}
		mesh
	}
}

pub(super) fn surface(
	ui: &Ui,
	response: &Response,
	rect: Rect,
	radius: f32,
	fill: C,
	accent: C,
	active: bool,
) {
	if !ui.is_rect_visible(rect) || rect.width().min(rect.height()) < 2. {
		return;
	}
	let settings = SETTINGS.get();
	if settings.material == 0 {
		ui.painter().rect_filled(rect, radius, fill);
		return;
	}
	let ctx = ui.ctx();
	let reduced = crate::motion::reduced(ctx);
	let enabled = ui.is_enabled() && response.enabled();
	let hover = enabled && (response.hovered() || response.has_focus());
	let hot = if reduced {
		if hover { 1. } else { 0. }
	} else {
		smooth(ctx.animate_bool_with_time(response.id.with("fluid-hover"), hover, 0.165))
	};
	let liquid = settings.material == 1;
	let down = if enabled { press(response) } else { 0. };
	let mut cursor = vec2(-0.45, -0.75);
	if liquid && hot > 0. && !reduced {
		if let Some(pos) = response.hover_pos() {
			cursor =
				((pos - rect.center()) * 2. / rect.size()).clamp(Vec2::splat(-1.), Vec2::splat(1.));
		}
		cursor.x = ctx.animate_value_with_time(response.id.with("fluid-x"), cursor.x, 0.068);
		cursor.y = ctx.animate_value_with_time(response.id.with("fluid-y"), cursor.y, 0.068);
	}
	let p = design::palette(ui);
	let contrast = if design::contrast(p.text_strong, fill) > 3. {
		p.text_strong
	} else if design::contrast(C::WHITE, fill) > 3. {
		C::WHITE
	} else {
		C::BLACK
	};
	let face = Face {
		liquid,
		fill,
		accent: accent.to_opaque(),
		gloss: f32::from(settings.gloss) * if enabled { 0.01 } else { 0.002 },
		hot,
		down,
		cursor,
		focus: (enabled && response.has_focus()).then_some(contrast),
		active,
		light: ctx.theme() == egui::Theme::Light,
		pixel: 1. / ui.painter().pixels_per_point().max(0.5),
	};
	ui.painter().add(egui::Shape::mesh(face.mesh(rect, radius)));
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn neutral_controls_reserve_the_bright_rim_for_hover() {
		let rect = Rect::from_min_size(Pos2::ZERO, vec2(36., 36.));
		let mut face = Face {
			liquid: true,
			fill: C::from_rgb(28, 36, 53),
			accent: C::from_rgb(112, 82, 214),
			hot: 0.,
			down: 0.,
			cursor: vec2(-0.45, -0.75),
			gloss: 1.,
			focus: None,
			active: false,
			light: false,
			pixel: 1.,
		};
		let brightest = |mesh: &Mesh| mesh.vertices.iter().map(|v| v.color.r()).max().unwrap();
		for liquid in [true, false] {
			face.liquid = liquid;
			face.hot = 0.;
			let idle = face.mesh(rect, 12.);
			face.hot = 1.;
			let hover = face.mesh(rect, 12.);
			assert!(brightest(&idle) < 110);
			assert!(brightest(&hover) > brightest(&idle));
			assert!(design::contrast(C::WHITE, idle.vertices[0].color) > 4.5);
		}
	}

	#[test]
	fn fluid_edges_are_finite_and_respond_to_cursor_without_layout_changes() {
		for width in [22., 42., 172.] {
			let rect = Rect::from_min_size(Pos2::ZERO, vec2(width, 34.));
			let mut face = Face {
				liquid: true,
				fill: C::from_rgb(28, 36, 53),
				accent: C::BLUE,
				hot: 1.,
				down: 0.,
				cursor: vec2(1., 0.),
				gloss: 1.,
				focus: None,
				active: true,
				light: false,
				pixel: 1.,
			};
			let right = face.mesh(rect, 18.);
			face.cursor = vec2(-1., 0.);
			let left = face.mesh(rect, 18.);
			assert_eq!(right.vertices[0].pos, rect.center());
			assert_eq!(right.vertices[0].color, face.fill);
			assert!(
				right
					.vertices
					.iter()
					.zip(&left.vertices)
					.any(|(a, b)| a.pos != b.pos)
			);
			for mesh in [right, left] {
				assert!(
					mesh.indices
						.iter()
						.all(|i| (*i as usize) < mesh.vertices.len())
				);
				assert!(mesh.vertices.iter().all(|v| v.pos.is_finite()));
			}
		}
	}
}
