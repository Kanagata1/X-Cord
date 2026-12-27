use crate::design;
use egui::{Order, Rect, Shape, Stroke, epaint::ClippedShape, layers::ShapeIdx, vec2};

pub(crate) struct Lifted {
	shapes: Vec<ClippedShape>,
	rect: Rect,
	grab: f32,
}

#[cfg(test)]
impl Lifted {
	pub fn covers(&self, pointer: egui::Pos2) -> bool {
		!self.shapes.is_empty() && self.rect.contains(pointer)
	}
}

pub(crate) struct Watch {
	busy: bool,
	row: (ShapeIdx, f32),
}

impl Watch {
	pub fn new(ui: &egui::Ui, lifted: &mut Option<Lifted>) -> Self {
		let busy = egui::DragAndDrop::has_any_payload(ui.ctx());
		if !busy {
			*lifted = None;
		}
		Self {
			busy,
			row: Self::here(ui),
		}
	}
	fn here(ui: &egui::Ui) -> (ShapeIdx, f32) {
		let next = ui.ctx().graphics(|graphics| {
			graphics
				.get(ui.layer_id())
				.map_or(ShapeIdx(0), |list| list.next_idx())
		});
		(next, ui.cursor().top())
	}
	pub fn row_done(&mut self, ui: &egui::Ui, lifted: &mut Option<Lifted>) {
		let (start, top) = std::mem::replace(&mut self.row, Self::here(ui));
		if self.busy || !egui::DragAndDrop::has_any_payload(ui.ctx()) {
			return;
		}
		self.busy = true;
		let Some(grab) = ui.input(|input| input.pointer.press_origin()) else {
			return;
		};
		let shapes = ui.ctx().graphics(|graphics| {
			graphics
				.get(ui.layer_id())
				.into_iter()
				.flat_map(|list| list.all_entries().skip(start.0))
				.cloned()
				.collect()
		});
		*lifted = Some(Lifted {
			shapes,
			rect: Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=self.row.1),
			grab: grab.y - top,
		});
	}
}

pub(crate) fn show(ui: &egui::Ui, lifted: Option<&Lifted>, list: Rect) -> egui::Painter {
	let ctx = ui.ctx();
	let over = ctx.layer_painter(egui::LayerId::new(
		Order::Tooltip,
		egui::Id::unique("lifted-row"),
	));
	if let Some(lifted) = lifted
		&& egui::DragAndDrop::has_any_payload(ctx)
		&& let Some(pointer) = ctx.pointer_hover_pos()
	{
		ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
		// It keeps to its list's column, like a dragged server or role.
		let offset = vec2(6.0, pointer.y - lifted.grab - lifted.rect.top());
		let colors = design::palette(ui);
		over.add(
			egui::epaint::Shadow {
				offset: [0, 4],
				blur: 14,
				spread: 0,
				color: egui::Color32::from_black_alpha(70),
			}
			.as_shape(lifted.rect.translate(offset), 8),
		);
		over.rect(
			lifted.rect.translate(offset),
			8,
			colors.raised.to_opaque(),
			Stroke::new(1.0, colors.border),
			egui::StrokeKind::Inside,
		);
		for ClippedShape {
			clip_rect, shape, ..
		} in &lifted.shapes
		{
			if matches!(shape, Shape::Noop) {
				continue;
			}
			let mut shape = shape.clone();
			shape.translate(offset);
			over.with_clip_rect(clip_rect.translate(offset)).add(shape);
		}
	}
	over.with_clip_rect(list.expand2(vec2(0.0, 2.0)))
}
