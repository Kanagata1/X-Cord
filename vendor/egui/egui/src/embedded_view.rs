
use emath::{Rect, Vec2};

use crate::layers::GraphicLayers;
use crate::{Id, LayerId, Memory, Response, Sense, Ui, Widget, WidgetRects};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum EmbeddedViewPlacement {
    #[default]
    Below,

    Above,
}

#[must_use = "You should put this widget in a ui with `ui.add(widget);`"]
#[derive(Clone, Copy, Debug)]
pub struct EmbeddedView {
    id: Id,
    size: Option<Vec2>,
    side: EmbeddedViewPlacement,
    clear: Option<bool>,
}

impl EmbeddedView {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            size: None,
            side: EmbeddedViewPlacement::Below,
            clear: None,
        }
    }

    #[inline]
    pub fn size(mut self, size: Vec2) -> Self {
        self.size = Some(size);
        self
    }

    #[inline]
    pub fn placement(mut self, side: EmbeddedViewPlacement) -> Self {
        self.side = side;
        self
    }

    #[inline]
    pub fn above(self) -> Self {
        self.placement(EmbeddedViewPlacement::Above)
    }

    #[inline]
    pub fn below(self) -> Self {
        self.placement(EmbeddedViewPlacement::Below)
    }

    #[inline]
    pub fn clear(mut self, clear: bool) -> Self {
        self.clear = Some(clear);
        self
    }
}

impl EmbeddedView {
    pub fn show_in(self, ui: &Ui, rect: Rect) {
        let Self {
            id,
            size: _,
            side,
            clear,
        } = self;
        if !ui.is_rect_visible(rect) {
            return;
        }
        if clear.unwrap_or(side == EmbeddedViewPlacement::Below) {
            // The painter's clip rect limits the clear to the visible part of `rect`.
            ui.painter().add(epaint::Shape::Clear(rect));
        }
        let shown = EmbeddedViewShown {
            id,
            side,
            layer: ui.layer_id(),
            rect,
            visible: rect.intersect(ui.clip_rect()),
        };
        ui.ctx()
            .pass_state_mut(|state| state.embedded_views.push(shown));
    }
}

impl Widget for EmbeddedView {
    fn ui(self, ui: &mut Ui) -> Response {
        let (_, rect) = ui.allocate_space(self.size.unwrap_or_else(|| ui.available_size()));
        let response = ui.interact(rect, self.id, Sense::click_and_drag());
        self.show_in(ui, rect);
        response
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct EmbeddedViewOutput {
    pub id: Id,

    pub side: EmbeddedViewPlacement,

    pub z_index: usize,

    pub rect: Rect,

    pub visible: Rect,

    pub egui_paint_areas: Vec<Rect>,

    pub egui_input_areas: Vec<Rect>,
}

impl EmbeddedViewOutput {
    pub fn view_input_areas(&self) -> Vec<Rect> {
        self.visible.subtract(&self.egui_input_areas)
    }

    pub fn view_paint_areas(&self) -> Vec<Rect> {
        self.visible.subtract(&self.egui_paint_areas)
    }

    pub fn view_input_and_paint_areas(&self) -> Vec<Rect> {
        let egui_areas = [&self.egui_paint_areas[..], &self.egui_input_areas[..]].concat();
        self.visible.subtract(&egui_areas)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct EmbeddedViewShown {
    pub id: Id,
    pub side: EmbeddedViewPlacement,
    pub layer: LayerId,

    pub rect: Rect,

    pub visible: Rect,
}

pub(crate) fn outputs(
    shown: &[EmbeddedViewShown],
    memory: &Memory,
    widgets: &WidgetRects,
    graphics: &GraphicLayers,
    pixels_per_point: f32,
) -> Vec<EmbeddedViewOutput> {
    use emath::GuiRounding as _;

    if shown.is_empty() {
        return Vec::new();
    }
    let order = memory.layer_ids().collect::<Vec<_>>();
    let areas = memory.areas();
    // Rects are recorded in the coordinates of their layer.
    let to_global = |layer: LayerId, rect: Rect| match memory.to_global.get(&layer) {
        Some(to_global) => *to_global * rect,
        None => rect,
    };

    // The layers that aren't areas, such as the one of a drag-and-drop preview. egui paints
    // them after the areas of the same `Order`, see `GraphicLayers::drain`.
    let mut other_layers: Vec<LayerId> =
        core::iter::chain(graphics.painted_layer_ids(), widgets.layer_ids())
            .filter(|layer| !order.contains(layer))
            .collect();
    other_layers.sort_by_key(|layer| (layer.order, layer.id.value()));
    other_layers.dedup();

    shown
        .iter()
        .map(|view| {
            let rect = to_global(view.layer, view.rect);
            let visible = to_global(view.layer, view.visible).round_to_pixels(pixels_per_point);

            let in_order = order.iter().rposition(|layer| *layer == view.layer);
            // A view in a layer that isn't an area is in front of the areas of its `Order`.
            let z_index = in_order.map_or_else(
                || {
                    order
                        .iter()
                        .rposition(|layer| layer.order <= view.layer.order)
                        .map_or(0, |i| i + 1)
                },
                |i| i + 1,
            );
            let areas_above = &order[z_index..];
            let others_above: Vec<LayerId> = other_layers
                .iter()
                .copied()
                .filter(|layer| *layer != view.layer)
                .filter(|layer| {
                    view.layer.order < layer.order
                        || (view.layer.order == layer.order && in_order.is_some())
                })
                .collect();

            let area_rects = areas_above
                .iter()
                .filter(|layer| areas.is_visible(layer))
                .filter_map(|layer| Some(to_global(*layer, memory.area_rect(layer.id)?)));
            let painted_bounds = others_above.iter().filter_map(|layer| {
                let bounds = graphics
                    .get(*layer)?
                    .all_entries()
                    .map(|shape| {
                        shape
                            .shape
                            .visual_bounding_rect()
                            .intersect(shape.clip_rect)
                    })
                    .filter(Rect::is_positive)
                    .reduce(Rect::union)?;
                Some(to_global(*layer, bounds))
            });
            let egui_paint_areas = core::iter::chain(area_rects, painted_bounds)
                .map(|rect| rect.intersect(visible))
                .filter(Rect::is_positive)
                .collect();

            let egui_input_areas = core::iter::chain(areas_above, &others_above)
                .flat_map(|layer| widgets.get_layer(*layer))
                .filter(|widget| widget.sense.interactive())
                .map(|widget| to_global(widget.layer_id, widget.interact_rect).intersect(visible))
                .filter(Rect::is_positive)
                .collect();

            EmbeddedViewOutput {
                id: view.id,
                side: view.side,
                rect,
                visible,
                egui_paint_areas,
                egui_input_areas: without_contained(egui_input_areas),
                z_index,
            }
        })
        .collect()
}

fn without_contained(mut rects: Vec<Rect>) -> Vec<Rect> {
    // Sorting by area, largest first, means a rect can only lie inside one that was kept before
    // it.
    rects.sort_by(|a, b| b.area().total_cmp(&a.area()));
    let mut kept: Vec<Rect> = Vec::with_capacity(rects.len());
    for rect in rects {
        if !kept.iter().any(|outer| outer.contains_rect(rect)) {
            kept.push(rect);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use emath::{Rect, pos2, vec2};

    use crate::{Context, EmbeddedView, EmbeddedViewOutput, Id, LayerId, Order, RawInput};

    fn view_with(mut more: impl FnMut(&mut crate::Ui)) -> Option<EmbeddedViewOutput> {
        let ctx = Context::default();
        let mut output = None;
        for _ in 0..3 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
                ..Default::default()
            };
            let mut full_output = ctx.run_ui(input, |ui| {
                ui.add(EmbeddedView::new(Id::unique("view")).size(vec2(400.0, 300.0)));
                more(ui);
            });
            full_output.textures_delta.clear();
            output = full_output
                .platform_output
                .embedded_views
                .into_iter()
                .next();
        }
        output
    }

    #[test]
    fn a_view_alone_has_no_egui_areas() {
        let view = view_with(|_| {}).expect("shown");
        assert!(view.egui_paint_areas.is_empty(), "{view:?}");
        assert!(view.egui_input_areas.is_empty(), "{view:?}");
    }

    #[test]
    fn a_window_over_a_view_is_an_egui_paint_and_input_area() {
        let view = view_with(|ui| {
            crate::Window::new("Over the view")
                .fixed_pos(pos2(100.0, 100.0))
                .show(ui.ctx(), |ui| ui.label("Hello"));
        })
        .expect("shown");
        assert_eq!(view.egui_paint_areas.len(), 1, "{view:?}");
        assert!(
            view.egui_paint_areas[0].contains(pos2(110.0, 110.0)),
            "{view:?}"
        );
        // The window's own interact rect covers all of its contents, and its resize handles
        // reach a little past them, so one input area contains the whole paint area.
        assert!(
            view.egui_input_areas
                .iter()
                .any(|area| area.contains_rect(view.egui_paint_areas[0])),
            "{view:?}"
        );
    }

    #[test]
    fn a_modal_takes_all_the_input_of_a_view() {
        let view = view_with(|ui| {
            crate::Modal::new(Id::unique("modal")).show(ui.ctx(), |ui| ui.label("Modal"));
        })
        .expect("shown");
        assert!(view.egui_input_areas.contains(&view.visible), "{view:?}");
        assert!(view.view_input_areas().is_empty(), "{view:?}");
    }

    #[test]
    fn only_a_view_below_clears_its_rect() {
        let clears = |view: EmbeddedView| {
            let ctx = Context::default();
            let mut output = ctx.run_ui(RawInput::default(), |ui| {
                ui.add(view.size(vec2(100.0, 100.0)));
            });
            output.textures_delta.clear();
            assert_eq!(output.platform_output.embedded_views[0].side, view.side);
            output
                .shapes
                .iter()
                .any(|shape| matches!(shape.shape, epaint::Shape::Clear(_)))
        };
        let view = EmbeddedView::new(Id::unique("view"));
        assert!(clears(view));
        assert!(!clears(view.clear(false)));
        assert!(!clears(view.above()));
        assert!(clears(view.above().clear(true)));
    }

    #[test]
    fn a_view_in_an_invisible_ui_is_not_shown() {
        let ctx = Context::default();
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            ui.set_invisible();
            ui.add(EmbeddedView::new(Id::unique("view")).size(vec2(400.0, 300.0)));
        });
        output.textures_delta.clear();
        assert!(output.platform_output.embedded_views.is_empty());
    }

    #[test]
    fn a_clipped_out_view_is_not_shown() {
        let ctx = Context::default();
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            ui.set_clip_rect(Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0)));
            ui.add_space(100.0);
            ui.add(EmbeddedView::new(Id::unique("view")).size(vec2(400.0, 300.0)));
        });
        output.textures_delta.clear();
        assert!(output.platform_output.embedded_views.is_empty());
    }

    fn views_of(mut add: impl FnMut(&mut crate::Ui)) -> Vec<EmbeddedViewOutput> {
        let ctx = Context::default();
        let mut views = Vec::new();
        for _ in 0..3 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
                ..Default::default()
            };
            let mut full_output = ctx.run_ui(input, |ui| add(ui));
            full_output.textures_delta.clear();
            views = full_output.platform_output.embedded_views;
        }
        views
    }

    #[test]
    fn a_view_in_a_transformed_layer_is_reported_where_it_is_on_screen() {
        let layer = LayerId::new(Order::Middle, Id::unique("moved"));
        let to_global = emath::TSTransform::new(vec2(100.0, 50.0), 2.0);
        let views = views_of(|ui| {
            ui.ctx().set_transform_layer(layer, to_global);
            crate::Area::new(layer.id)
                .order(layer.order)
                .fixed_pos(pos2(10.0, 20.0))
                .show(ui.ctx(), |ui| {
                    ui.add(EmbeddedView::new(Id::unique("view")).size(vec2(100.0, 80.0)));
                });
        });
        let in_layer = Rect::from_min_size(pos2(10.0, 20.0), vec2(100.0, 80.0));
        assert_eq!(views[0].rect, to_global * in_layer, "{views:?}");
        assert_eq!(views[0].visible, to_global * in_layer, "{views:?}");
    }

    #[test]
    fn a_button_put_over_a_view_in_its_own_layer_is_not_reported() {
        let button = Rect::from_min_size(pos2(50.0, 50.0), vec2(80.0, 20.0));
        let view = view_with(|ui| {
            ui.put(button, crate::Button::new("Over the view"));
        })
        .expect("shown");
        // Neither as painted over the view nor as taking its input: the two lists agree.
        assert!(view.egui_paint_areas.is_empty(), "{view:?}");
        assert!(view.egui_input_areas.is_empty(), "{view:?}");
    }

    #[test]
    fn a_view_in_a_layer_that_is_not_an_area_knows_what_is_above_it() {
        let layer = LayerId::new(Order::Background, Id::unique("not an area"));
        let views = views_of(|ui| {
            ui.scope_builder(crate::UiBuilder::new().layer_id(layer), |ui| {
                ui.add(EmbeddedView::new(Id::unique("view")).size(vec2(400.0, 300.0)));
            });
            crate::Window::new("Over the view")
                .fixed_pos(pos2(100.0, 100.0))
                .show(ui.ctx(), |ui| ui.label("Hello"));
        });
        assert_eq!(views[0].egui_paint_areas.len(), 1, "{views:?}");
        assert!(!views[0].egui_input_areas.is_empty(), "{views:?}");
    }

    #[test]
    fn painting_to_a_layer_in_front_that_is_not_an_area_is_a_paint_area() {
        // Like the preview of a drag-and-drop.
        let painted = Rect::from_min_size(pos2(50.0, 50.0), vec2(40.0, 30.0));
        let view = view_with(|ui| {
            let layer = LayerId::new(Order::Tooltip, Id::unique("preview"));
            ui.ctx()
                .layer_painter(layer)
                .rect_filled(painted, 0.0, crate::Color32::RED);
        })
        .expect("shown");
        assert_eq!(view.egui_paint_areas.len(), 1, "{view:?}");
        assert!(view.egui_paint_areas[0].contains_rect(painted), "{view:?}");
        assert!(view.egui_input_areas.is_empty(), "{view:?}");
    }
}
