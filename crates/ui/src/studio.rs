use super::{MessagingUi, design};
use egui::{Align2, Color32 as C, FontId, Rect, Shape, Ui, pos2, vec2};

// Stored in this order: surface, corners, padding, width, tint, marker,
// call artwork, outline, stars, include server channels.
type Look = [u8; 10];
const DEFAULT: Look = [1, 10, 4, 97, 0, 0, 0, 0, 0, 0];
pub(super) fn look(raw: Option<Look>) -> Look {
	let mut v = raw.unwrap_or(DEFAULT);
	for (n, (min, max)) in v.iter_mut().zip([
		(0, 2),
		(0, 26),
		(2, 14),
		(60, 100),
		(0, 48),
		(0, 1),
		(0, 3),
		(0, 1),
		(0, 1),
		(0, 1),
	]) {
		*n = (*n).clamp(min, max);
	}
	v
}
pub(super) fn wall(ui:&Ui,area:Rect,width:u8){
    if !area.is_positive() || design::liquid(ui){return;}
    let p=design::palette(ui);
    let paint=ui.painter().with_clip_rect(area);
    let col=column(area,width);
    match crate::workspace::style()[0]{
        5=>{
            let mut last=None;
            for i in 1..=104{
                let x=(i*947%109) as f32/109.;
                let y=(i*i*73%137) as f32/137.;
                let c=area.min+area.size()*vec2(x,y);
                let tone=design::mix(p.accent,p.text_strong,0.6).gamma_multiply(if i%6==0{0.6}else{0.29});
                paint.circle_filled(c,if i%6==0{1.7}else{0.9},tone);
                if let Some(b)=last && c.distance(b)<180. {paint.line_segment([b,c],(0.7,tone.gamma_multiply(0.5)));}
                last=Some(c);
            }
        }
        6=>{
            for x in [col.left()-6.,col.right()+6.]{paint.vline(x,area.y_range(),(1.,p.border));}
            if col.left()-area.left()>84.{
                let c=pos2((col.left()+area.left())*0.5,area.top()+54.);
                paint.text(c,Align2::CENTER_CENTER,"§",FontId::proportional(44.),p.accent);
                paint.hline(c.x-18.0..=c.x+18.,c.y+38.,(1.,p.accent));
            }
        }
        _=>{}
    }
}
pub(super) fn column(mut bounds: Rect, width: u8) -> Rect {
	let inset = (bounds.width() * (1. - f32::from(width) / 100.) * 0.5)
		.clamp(0., ((bounds.width() - 380.) / 2.).max(0.));
	bounds.min.x += inset;
	bounds.max.x -= inset;
	bounds
}
pub(super) fn message_shape(ui: &Ui, rect: Rect, v: Look, own: bool) -> Shape {
	let p = design::palette(ui);
	let r = rect.shrink2(vec2(5., 2.));
	let mut layers = Vec::with_capacity(3);
	let base = match v[0] {
		1 => p.chat,
		2 => design::mix(p.chat, p.raised, 0.42),
		_ => p.raised,
	};
	let tint = if own {
		f32::from(v[4]) / 100. * if ui.visuals().dark_mode { 1. } else { 0.6 }
	} else {
		0.
	};
	if crate::workspace::style()[0]!=7 && v[0]==1 && tint==0. && v[7]==0 && (!own||v[5]==0){return Shape::Noop;}
    let fill = design::mix(base, p.accent, tint);
    let fill = if design::liquid(ui) {fill.gamma_multiply(0.52)} else {fill};
	let mut body = egui::epaint::RectShape::filled(r, v[1], fill);
	if v[7] != 0 {
		body.stroke = egui::Stroke::new(
			1.,
			design::mix(p.border, p.accent, if own { 0.42 } else { 0. }),
		);
	}
	layers.push(Shape::Rect(body));
    if crate::workspace::style()[0]==7{
        let at=r.left_center()+vec2(4.,0.);
        layers.push(Shape::line_segment([pos2(at.x,r.top()-2.),pos2(at.x,r.bottom()+2.)],(1.,p.border)));
        layers.push(Shape::circle_filled(at,4.,if own{p.accent}else{p.muted}));
    }
	if v[0] == 2 {
		layers.push(Shape::line_segment(
			[
				r.left_bottom() + vec2(12., 0.),
				r.right_bottom() - vec2(12., 0.),
			],
			(1., p.border),
		))
	}
	if own && v[5] != 0 && crate::workspace::style()[0]!=7 {
		let mark = Rect::from_center_size(
			r.left_center() + vec2(5., 0.),
			vec2(3., (r.height() - 14.).clamp(5., 46.)),
		);
		layers.push(Shape::rect_filled(
			mark,
			2,
			design::mix(p.accent, p.text_strong, 0.25),
		));
	}
	Shape::Vec(layers)
}
pub(super) fn cover(ui: &Ui, r: Rect, v: Look) {
	if v[6] == 0 {
		crate::nova::landscape(ui, r);
	}
	let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
	let at = |x: f32, y: f32| r.min + r.size() * vec2(x, y);
	if v[6] != 0 {
		let accent = design::palette(ui).accent;
		let base = design::mix(C::from_rgb(16, 19, 37), accent, 0.12);
		painter.rect_filled(r, 18, base);
		if v[6] == 1 {
			crate::scene::panorama(ui,r,15,18,0.84,0.54);
		} else if v[6] == 2 {
			for j in 0..22 {
				let line = (0..=96)
					.map(|i| {
						let x = i as f32 / 96.;
						at(
							x,
							0.62 + (x * 7. + j as f32 * 0.08).sin() * 0.16
								+ (j as f32 - 11.) * 0.022,
						)
					})
					.collect();
				painter.add(Shape::line(
					line,
					(1.6, design::mix(base, accent, 0.15 + j as f32 * 0.03)),
				));
			}
		}
	}
	if v[8] != 0 {
		for n in 1..68 {
			let x = ((n * 103) % 149) as f32 / 149.;
			let y = ((n * 61) % 107) as f32 / 107.;
			if x > 0.38 && y > 0.17 && y < 0.92 {
				let c = at(x, y);
				painter.circle_filled(
					c,
					if n % 4 == 0 { 1.6 } else { 0.9 },
					C::from_white_alpha(150),
				);
				if n % 9 == 0 {
					for d in [vec2(0., 4.), vec2(3., 0.)] {
						painter.line_segment([c - d, c + d], (1., C::WHITE));
					}
				}
			}
		}
	}
}
fn toggle(ui: &mut Ui, label: &str, n: &mut u8) {
	let mut b = *n != 0;
	design::switch(ui, label, None, &mut b);
	*n = u8::from(b);
}
impl MessagingUi {
	pub(super) fn studio_dialog(&mut self, ctx: &egui::Context) {
		let modal = egui::Modal::new(egui::Id::unique("nova-studio")).show(ctx, |ui| {
			ui.set_width((ctx.content_rect().width() - 60.).clamp(270., 480.));
			ui.horizontal(|ui| {
				ui.label(design::semibold(ui, "Оформление", 22.));
				ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
					if ui.button("Готово").clicked() {
						self.studio_open = false
					}
				});
			});
			egui::ScrollArea::vertical()
				.id_salt(("studio", self.studio_tab))
                .auto_shrink([false,false])
				.max_height((ctx.content_rect().height() - 110.).max(150.))
				.show(ui, |ui| self.style_controls(ui));
		});
		if modal.should_close() {
			self.studio_open = false
		}
	}
	pub(super) fn studio_controls(&mut self, ui: &mut Ui) {
		let mut v = look(self.nova_chat);
		let old = v;
		let mut accent = self.primary_color;
		let p = design::palette(ui);
		let (rect, _) =
			ui.allocate_exact_size(vec2(ui.available_width(), 166.), egui::Sense::hover());
		let banner = rect.with_max_y(rect.top() + 57.);
		if crate::scene::banner(){crate::scene::cover(ui,banner);}else{cover(ui, banner, v);}
		ui.painter().text(
			banner.left_center() + vec2(16., 0.),
			Align2::LEFT_CENTER,
			"X-Cord   /   Nova",
			FontId::proportional(17.),
			C::WHITE,
		);
		for (k, name, body) in [(0, "Алекс", "На связи?"), (1, "Вы", "Да, начинаем!")]
		{
			let y = rect.top() + 62. + k as f32 * 51.;
			let row = column(
				Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), 50.)),
				v[3],
			)
			.shrink2(vec2(0., v[2] as f32 * 0.34));
			ui.painter().add(if crate::scene::active() && crate::scene::state()[6]!=0{crate::scene::bubble(ui,row,k==1,v)}else{message_shape(ui, row, v, k == 1)});
			let c = row.left_center() + vec2(25., 0.);
			ui.painter().circle_filled(
				c,
				10.,
				if k == 0 {
					C::from_rgb(41, 166, 153)
				} else {
					p.accent
				},
			);
			ui.painter().text(
				c + vec2(18., 0.),
				Align2::LEFT_CENTER,
				name,
				FontId::proportional(14.),
				p.text_strong,
			);
			ui.painter().text(
				c + vec2(78., 0.),
				Align2::LEFT_CENTER,
				body,
				FontId::proportional(0.14 * f32::from(self.text_sizes.chat)),
				p.text,
			);
		}
		ui.label(design::semibold(ui, "Готовые стили", 15.));
		ui.horizontal_wrapped(|ui| {
			for (name, tone, style) in [
				("Металл", [112, 86, 224], [0,15,6,96,23,1,1,0,1,0]),
				("Прибой", [17, 142, 146], [2, 8, 7, 92, 16, 1, 2, 0, 0, 0]),
				("Рубин", [201, 74, 93], [0, 22, 10, 86, 21, 0, 0, 1, 1, 0]),
				("Графит", [82, 101, 135], [1, 4, 3, 100, 8, 1, 3, 0, 0, 0]),
			] {
				if ui
					.add(
						egui::Button::new(egui::RichText::new(name).color(C::WHITE).strong())
							.fill(C::from_rgb(tone[0], tone[1], tone[2]))
							.corner_radius(10)
							.min_size(vec2(103., 34.)),
					)
					.clicked()
				{
					accent = Some(tone);
					v = style;
                    let mut layout=crate::workspace::style();
                    layout[5]=1;
                    self.workspace_style=Some(layout);
                    self.sync_workspace_style();
                    self.adjust_scene(5,0);self.adjust_scene(6,0);self.reading_preferences.compact_messages = false;
				}
			}
		});
		ui.add_space(5.);
		ui.horizontal_wrapped(|ui| {
			ui.label("Акцент");
			for color in [
				[120, 92, 232],
				[60, 114, 225],
				[14, 146, 153],
				[45, 146, 97],
				[208, 117, 43],
				[204, 72, 91],
				[196, 77, 162],
			] {
				let (r, hit) = ui.allocate_exact_size(vec2(27., 30.), egui::Sense::click());
				ui.painter().circle_filled(
					r.center(),
					10.,
					C::from_rgb(color[0], color[1], color[2]),
				);
				if hit.hovered() || Some(color) == accent {
					ui.painter().circle_stroke(r.center(), 12., (1.5, p.text));
				}
				if hit.clicked() {
					accent = Some(color);
				}
			}
			let mut rgb =
				accent.unwrap_or(p.accent.to_srgba_unmultiplied()[..3].try_into().unwrap());
			if ui.color_edit_button_srgb(&mut rgb).changed() {
				accent = Some(rgb);
			}
		});
		if self.reading_preferences.compact_messages {
			ui.label("Включён компактный режим. В нём карточки скрыты.");
			if ui.button("Показать карточки").clicked() {
				self.reading_preferences.compact_messages = false;
			}
		}
		if let Some(i) = design::segmented(ui, &["Карточки", "Лента", "Разделители"], v[0] as usize)
		{
			v[0] = i as u8;self.adjust_scene(6,0);
			self.reading_preferences.compact_messages = false;
		}
		design::slider_row(
			ui,
			"Текст сообщений",
			None,
			&mut self.text_sizes.chat,
			model::TextSizes::RANGE,
			"%",
		);
		design::slider_row(ui, "Ширина ленты", None, &mut v[3], 60..=100, "%");
		design::slider_row(
			ui,
			"Отступ внутри сообщения",
			None,
			&mut v[2],
			2..=14,
			" px",
		);
		ui.collapsing("Форма и цвет сообщений", |ui| {
			if design::slider_row(ui, "Скругление", None, &mut v[1], 0..=26, " px").changed(){self.adjust_scene(7,v[1]);}
			design::slider_row(ui, "Цвет своих сообщений", None, &mut v[4], 0..=48, "%");
			toggle(ui, "Полоска у своих сообщений", &mut v[5]);
			toggle(ui, "Контур карточек", &mut v[7]);
			toggle(ui, "Применять стиль и на серверах", &mut v[9]);
		});
		ui.collapsing("Обложка звонка", |ui| {
			if let Some(i) = design::segmented(
				ui,
				&["Оптика", "Металл", "Линии", "Однотонная"],
				v[6] as usize,
			) {
				v[6] = i as u8;self.adjust_scene(5,0);
                let mut style=crate::workspace::style();
                style[5]=1;
                self.workspace_style=Some(style);
                self.sync_workspace_style();
			}
			toggle(ui, "Звёзды", &mut v[8]);
		});
		ui.collapsing("Списки и прокрутка", |ui| {
			design::slider_row(
				ui,
				"Названия чатов",
				None,
				&mut self.text_sizes.channels,
				model::TextSizes::RANGE,
				"%",
			);
			design::slider_row(
				ui,
				"Имена участников",
				None,
				&mut self.text_sizes.members,
				model::TextSizes::RANGE,
				"%",
			);
			design::switch(
				ui,
				"Плавная прокрутка",
				None,
				&mut self.reading_preferences.smooth_scrolling,
			);
			design::switch(
				ui,
				"Анимация GIF",
				None,
				&mut self.reading_preferences.animate_gifs,
			);
		});
		if ui.button("Вернуть оформление Nova").clicked() {
			v = DEFAULT;
			accent = None;
			self.text_sizes = Default::default();
			self.reading_preferences.compact_messages = false;
		}
		if accent != self.primary_color {
			self.primary_color = accent;
			design::set_primary_color(accent);
			design::apply(ui.ctx());
		}
		if v != old {
			self.nova_chat = Some(v);
		}
	}
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn studio_column_stays_centered() {
		for w in [300., 500., 1440.] {
			let bounds = Rect::from_min_size(pos2(11., 5.), vec2(w, 800.));
			for percent in [60, 85, 100] {
				let r = column(bounds, percent);
				assert_eq!(r.center(), bounds.center());
				assert!(r.width() <= w && r.width() >= w.min(380.));
			}
		}
	}
	#[test]
	fn studio_can_read_old_preferences() {
		assert_eq!(look(None), DEFAULT);
		assert_eq!(look(Some([255; 10])), [2, 26, 14, 100, 48, 1, 3, 1, 1, 1]);
	}
}
