
use egui::{Color32, Painter, Pos2, Rect, Response, Sense, Ui, Vec2, pos2, vec2};

const WIDTHS: [f32; 4] = [0.85, 0.65, 0.95, 0.55];
pub(crate) const MAX_ITEMS: usize = 128;

pub(crate) fn fill(ui: &Ui) -> Color32 {
	crate::design::palette(ui).muted.gamma_multiply(0.22)
}

pub(crate) fn width_factor(index: usize) -> f32 {
	WIDTHS[index % WIDTHS.len()]
}

pub(crate) fn bar(painter: &Painter, fill: Color32, min: Pos2, size: Vec2) {
	if size.x > 0.5 && size.y > 0.5 {
		let radius = (size.y * 0.5).min(4.0);
		painter.rect_filled(Rect::from_min_size(min, size), radius, fill);
	}
}

pub(crate) fn circle(painter: &Painter, fill: Color32, center: Pos2, radius: f32) {
	painter.circle_filled(center, radius, fill);
}

pub(crate) fn block(
	painter: &Painter,
	fill: Color32,
	rect: Rect,
	radius: impl Into<egui::CornerRadius>,
) {
	if rect.width() > 0.5 && rect.height() > 0.5 {
		painter.rect_filled(rect, radius, fill);
	}
}

pub(crate) fn frame_tint(fill: Color32) -> Color32 {
	fill.gamma_multiply(0.5)
}

pub(crate) fn outline(
	painter: &Painter,
	fill: Color32,
	rect: Rect,
	radius: impl Into<egui::CornerRadius>,
) {
	block(painter, frame_tint(fill), rect, radius);
}

pub(crate) const CONTROL_RADIUS: f32 = 8.0;

pub(crate) fn control(painter: &Painter, fill: Color32, rect: Rect, radius: f32) {
	block(painter, fill.gamma_multiply(0.6), rect, radius);
}

fn switch(painter: &Painter, fill: Color32, center: Pos2) {
	block(
		painter,
		fill,
		Rect::from_center_size(center, vec2(40.0, 24.0)),
		12.0,
	);
}

pub(crate) fn visible_count(ui: &Ui, pitch: f32, max: usize) -> usize {
	let room = ui.clip_rect().bottom() - ui.cursor().top();
	((room / pitch).ceil().max(1.0) as usize).min(max.min(MAX_ITEMS))
}

pub(crate) fn fitting_count(room: f32, pitch: f32, gap: f32) -> usize {
	(((room + gap) / pitch).floor().max(1.0) as usize).min(MAX_ITEMS)
}

fn region(ui: &mut Ui, size: Vec2, label: &str) -> (Rect, Response, Painter) {
	let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
	if !label.is_empty() {
		let label = label.to_owned();
		response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, false, label.clone()));
	}
	let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
	(rect, response, painter)
}

pub(crate) fn custom(
	ui: &mut Ui,
	label: &str,
	size: Vec2,
	paint: impl FnOnce(&Painter, Rect, Color32),
) -> Response {
	let fill = fill(ui);
	let (rect, response, painter) = region(ui, size, label);
	paint(&painter, rect, fill);
	response
}

fn lines(painter: &Painter, fill: Color32, origin: Pos2, width: f32, count: u8, seed: usize) {
	let mut y = origin.y;
	for line in 0..count {
		let (height, share) = if line == 0 {
			// A lone line stands for a name or title; above body lines it is a short heading.
			(
				12.0,
				if count == 1 { 0.6 } else { 0.45 } * width_factor(seed),
			)
		} else {
			(10.0, width_factor(seed + line as usize))
		};
		bar(
			painter,
			fill,
			pos2(origin.x, y),
			vec2(width * share, height),
		);
		y += height + 6.0;
	}
}

fn lines_height(count: u8) -> f32 {
	match count {
		0 => 0.0,
		count => 12.0 + f32::from(count - 1) * 16.0,
	}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Row {
	pub height: f32,
	pub avatar: f32,
	pub square: bool,
	pub lines: u8,
	pub inset: f32,
}

impl Row {
	pub(crate) const PERSON: Self = Self {
		height: 42.0,
		avatar: 32.0,
		square: false,
		lines: 2,
		inset: 8.0,
	};
}

pub(crate) fn rows(ui: &mut Ui, label: &str, row: Row, count: usize) -> Response {
	rows_spaced(ui, label, row, count, 0.0)
}

pub(crate) fn rows_spaced(ui: &mut Ui, label: &str, row: Row, count: usize, gap: f32) -> Response {
	let pitch = row.height + gap;
	let count = count.min(MAX_ITEMS);
	let width = ui.available_width();
	let height = (count as f32 * pitch - gap).max(0.0);
	let (rect, response, painter) = region(ui, vec2(width, height), label);
	let fill = fill(ui);
	for index in 0..count {
		let top = rect.top() + index as f32 * pitch;
		if top > painter.clip_rect().bottom() {
			break;
		}
		let slot = Rect::from_min_size(pos2(rect.left(), top), vec2(width, row.height));
		paint_row(&painter, fill, slot, row, index);
	}
	response
}

pub(crate) fn paint_row(painter: &Painter, fill: Color32, rect: Rect, row: Row, seed: usize) {
	let text_left = row.inset
		+ if row.avatar > 0.0 {
			row.avatar + 12.0
		} else {
			0.0
		};
	let text_width = (rect.width() - text_left - 8.0).clamp(0.0, 360.0);
	let middle = rect.center().y;
	if row.avatar > 0.0 {
		let center = pos2(rect.left() + row.inset + row.avatar * 0.5, middle);
		if row.square {
			block(
				painter,
				fill,
				Rect::from_center_size(center, Vec2::splat(row.avatar)),
				row.avatar * 0.25,
			);
		} else {
			circle(painter, fill, center, row.avatar * 0.5);
		}
	}
	let origin = pos2(
		rect.left() + text_left,
		middle - lines_height(row.lines) * 0.5,
	);
	lines(painter, fill, origin, text_width, row.lines, seed);
}

pub(crate) fn tiles(ui: &mut Ui, label: &str, tile: Vec2, gap: f32, count: usize) -> Response {
	let width = ui.available_width();
	// Tiles sized as `(width - gap * (n - 1)) / n` must give back exactly `n` columns, so allow
	// for the float error that division leaves behind.
	let columns = (((width + gap) / (tile.x + gap) + 1e-3).floor() as usize).max(1);
	let count = count.min(MAX_ITEMS);
	let row_count = count.div_ceil(columns);
	let height = (row_count as f32 * (tile.y + gap) - gap).max(0.0);
	let (rect, response, painter) = region(ui, vec2(width, height), label);
	let fill = fill(ui);
	for index in 0..count {
		let (row, column) = (index / columns, index % columns);
		let min = rect.min + vec2(column as f32 * (tile.x + gap), row as f32 * (tile.y + gap));
		block(&painter, fill, Rect::from_min_size(min, tile), 8.0);
	}
	response
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Card {
	pub height: f32,
	pub avatar: f32,
	pub gap: f32,
	pub lines: u8,
}

pub(crate) fn cards(ui: &mut Ui, label: &str, card: Card, count: usize) -> Response {
	let pitch = card.height + card.gap;
	let count = count.min(MAX_ITEMS);
	let width = ui.available_width();
	let height = (count as f32 * pitch - card.gap).max(0.0);
	let (rect, response, painter) = region(ui, vec2(width, height), label);
	let fill = fill(ui);
	for index in 0..count {
		let top = rect.top() + index as f32 * pitch;
		if top > painter.clip_rect().bottom() {
			break;
		}
		let frame = Rect::from_min_size(pos2(rect.left(), top), vec2(width, card.height));
		outline(&painter, fill, frame, 8.0);
		let inner = frame.shrink(12.0);
		let mut left = inner.left();
		if card.avatar > 0.0 {
			circle(
				&painter,
				fill,
				pos2(left + card.avatar * 0.5, inner.top() + card.avatar * 0.5),
				card.avatar * 0.5,
			);
			left += card.avatar + 12.0;
		}
		let text_width = (inner.right() - left).max(0.0);
		let line_count = match card.lines {
			0 => ((inner.height() - 12.0) / 16.0).floor().clamp(0.0, 3.0) as u8 + 1,
			count => count,
		};
		lines(
			&painter,
			fill,
			pos2(left, inner.top()),
			text_width,
			line_count,
			index,
		);
	}
	response
}

pub(crate) mod form {
	use super as skeleton;
	use crate::design;
	use egui::{FontId, Response, Ui, pos2, vec2};

	fn text_height(ui: &Ui, text: &str, font: FontId, width: f32) -> f32 {
		let text = crate::i18n::translate_if_key(text);
		ui.fonts_mut(|fonts| {
			fonts
				.layout(text, font, egui::Color32::PLACEHOLDER, width)
				.size()
				.y
		})
	}

	fn row_height(ui: &Ui, font: &FontId) -> f32 {
		ui.fonts_mut(|fonts| fonts.row_height(font))
	}

	pub(crate) fn input(ui: &mut Ui, label: &str, font: Option<FontId>, rows: usize) -> Response {
		let font = font.unwrap_or_else(|| egui::TextStyle::Body.resolve(ui.style()));
		let line = row_height(ui, &font) + ui.spacing().extra_text_line_spacing;
		// The input pads its rows by 9px above and below.
		let height = rows as f32 * line + 18.0;
		skeleton::custom(
			ui,
			label,
			vec2(ui.available_width(), height),
			|painter, rect, fill| skeleton::control(painter, fill, rect, skeleton::CONTROL_RADIUS),
		)
	}

	pub(crate) fn controls(ui: &mut Ui, label: &str, widths: &[f32], height: f32) -> Response {
		let available = ui.available_width();
		let total = widths.iter().sum::<f32>() + 8.0 * widths.len().saturating_sub(1) as f32;
		skeleton::custom(
			ui,
			label,
			vec2(total.min(available), height),
			|painter, rect, fill| {
				let mut left = rect.left();
				for width in widths {
					let slot = egui::Rect::from_min_size(
						pos2(left, rect.top()),
						vec2(width.min(rect.right() - left).max(0.0), height),
					);
					skeleton::control(painter, fill, slot, skeleton::CONTROL_RADIUS);
					left += width + 8.0;
				}
			},
		)
	}

	pub(crate) fn grid(
		ui: &mut Ui,
		label: &str,
		count: usize,
		columns: usize,
		cell: egui::Vec2,
	) -> Response {
		let rows = count.div_ceil(columns.max(1));
		let height = rows as f32 * (cell.y + 8.0) - 8.0;
		skeleton::custom(
			ui,
			label,
			vec2(ui.available_width(), height),
			|painter, rect, fill| {
				for index in 0..count {
					let (row, column) = (index / columns, index % columns);
					let min = rect.min
						+ vec2(column as f32 * (cell.x + 8.0), row as f32 * (cell.y + 8.0));
					skeleton::control(
						painter,
						fill,
						egui::Rect::from_min_size(min, cell),
						skeleton::CONTROL_RADIUS,
					);
				}
			},
		)
	}

	pub(crate) fn switch(ui: &mut Ui, label: &str, title: &str, detail: Option<&str>) -> Response {
		let text_width = (ui.available_width() - 64.0).max(80.0);
		let title_font = FontId::new(16.0, design::medium_family(ui.ctx()));
		let line = row_height(ui, &title_font);
		let title = text_height(ui, title, title_font, text_width);
		let detail =
			detail.map(|detail| text_height(ui, detail, FontId::proportional(13.0), text_width));
		let height = (title + detail.map_or(0.0, |d| d + 4.0)).max(24.0) + 16.0;
		skeleton::custom(
			ui,
			label,
			vec2(ui.available_width(), height),
			|painter, rect, fill| {
				let width = (text_width * 0.6).min(320.0);
				let top = rect.top() + 8.0;
				skeleton::bar(
					painter,
					fill,
					pos2(rect.left(), top + (line - 12.0) * 0.5),
					vec2(width, 12.0),
				);
				if detail.is_some() {
					skeleton::bar(
						painter,
						fill,
						pos2(rect.left(), top + title + 6.5),
						vec2(width * 1.2, 10.0),
					);
				}
				skeleton::switch(painter, fill, pos2(rect.right() - 20.0, top + title * 0.5));
			},
		)
	}

	pub(crate) fn radio(ui: &mut Ui, label: &str, title: &str, detail: Option<&str>) -> Response {
		let text_width = (ui.available_width() - 44.0).max(80.0);
		let title_font = FontId::new(15.0, design::medium_family(ui.ctx()));
		let line = row_height(ui, &title_font);
		let title = text_height(ui, title, title_font, text_width);
		let detail =
			detail.map(|detail| text_height(ui, detail, FontId::proportional(13.0), text_width));
		let height = (title + detail.map_or(0.0, |d| d + 2.0)).max(20.0) + 16.0;
		skeleton::custom(
			ui,
			label,
			vec2(ui.available_width(), height),
			|painter, rect, fill| {
				let top = rect.top() + 8.0;
				let width = (text_width * 0.5).min(280.0);
				skeleton::circle(
					painter,
					fill,
					pos2(rect.left() + 10.0, top + title * 0.5),
					9.0,
				);
				skeleton::bar(
					painter,
					fill,
					pos2(rect.left() + 32.0, top + (line - 12.0) * 0.5),
					vec2(width, 12.0),
				);
				if detail.is_some() {
					skeleton::bar(
						painter,
						fill,
						pos2(rect.left() + 32.0, top + title + 5.0),
						vec2(width * 1.3, 10.0),
					);
				}
			},
		)
	}
}
