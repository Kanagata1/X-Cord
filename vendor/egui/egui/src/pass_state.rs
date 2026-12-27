
use ahash::HashMap;

use crate::{Align, Id, IdMap, LayerId, Rangef, Rect, Vec2, WidgetRects, id::IdSet, style};

#[cfg(debug_assertions)]
use crate::{Align2, Color32, FontId, NumExt as _, Painter, pos2};

#[derive(Clone, Debug, Default)]
pub struct TooltipPassState {
    pub widget_tooltips: IdMap<PerWidgetTooltipState>,
}

impl TooltipPassState {
    pub fn clear(&mut self) {
        let Self { widget_tooltips } = self;
        widget_tooltips.clear();
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PerWidgetTooltipState {
    pub bounding_rect: Rect,

    pub tooltip_count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct PerLayerState {
    pub open_popups: IdSet,

    pub widget_with_tooltip: Option<Id>,
}

#[derive(Clone, Copy, Debug)]
pub struct ScrollTarget {
    // The range that the scroll area should scroll to.
    pub range: Rangef,

    pub align: Option<Align>,

    pub animation: style::ScrollAnimation,
}

impl ScrollTarget {
    pub fn new(range: Rangef, align: Option<Align>, animation: style::ScrollAnimation) -> Self {
        Self {
            range,
            align,
            animation,
        }
    }
}

#[derive(Clone)]
pub struct AccessKitPassState {
    pub nodes: IdMap<accesskit::Node>,
    pub parent_map: IdMap<Id>,

    pub focus_fallback: Option<Id>,
}

#[cfg(debug_assertions)]
#[derive(Clone)]
pub struct DebugRect {
    pub rect: Rect,
    pub callstack: String,
    pub is_clicking: bool,
}

#[cfg(debug_assertions)]
impl DebugRect {
    pub fn paint(self, painter: &Painter) {
        let Self {
            rect,
            callstack,
            is_clicking,
        } = self;

        let ctx = painter.ctx();

        // Paint rectangle around widget:
        {
            // Print width and height:
            let text_color = if ctx.global_style().visuals.dark_mode {
                Color32::WHITE
            } else {
                Color32::BLACK
            };
            painter.debug_text(
                rect.left_center() + 2.0 * Vec2::LEFT,
                Align2::RIGHT_CENTER,
                text_color,
                format!("H: {:.1}", rect.height()),
            );
            painter.debug_text(
                rect.center_top(),
                Align2::CENTER_BOTTOM,
                text_color,
                format!("W: {:.1}", rect.width()),
            );

            // Paint rect:
            let rect_fg_color = if is_clicking {
                Color32::WHITE
            } else {
                Color32::LIGHT_BLUE
            };
            let rect_bg_color = Color32::BLUE.gamma_multiply(0.5);
            painter.rect(
                rect,
                0.0,
                rect_bg_color,
                (1.0, rect_fg_color),
                crate::StrokeKind::Outside,
            );
        }

        if !callstack.is_empty() {
            let font_id = FontId::monospace(12.0);
            let text = format!("{callstack}\n\n(click to copy)");
            let text_color = Color32::WHITE;
            let galley = painter.layout_no_wrap(text, font_id, text_color);

            // Position the text either under or above:
            let content_rect = ctx.content_rect();
            let y = if galley.size().y <= rect.top() {
                // Above
                rect.top() - galley.size().y - 16.0
            } else {
                // Below
                rect.bottom()
            };

            let y = y
                .at_most(content_rect.bottom() - galley.size().y)
                .at_least(0.0);

            let x = rect
                .left()
                .at_most(content_rect.right() - galley.size().x)
                .at_least(0.0);
            let text_pos = pos2(x, y);

            let text_bg_color = Color32::from_black_alpha(180);
            let text_rect_stroke_color = if is_clicking {
                Color32::WHITE
            } else {
                text_bg_color
            };
            let text_rect = Rect::from_min_size(text_pos, galley.size());
            painter.rect(
                text_rect,
                0.0,
                text_bg_color,
                (1.0, text_rect_stroke_color),
                crate::StrokeKind::Middle,
            );
            painter.galley(text_pos, galley, text_color);

            if is_clicking {
                ctx.copy_text(callstack);
            }
        }
    }
}

#[derive(Clone)]
pub struct PassState {
    pub used_ids: IdMap<Rect>,

    pub widgets: WidgetRects,

    pub layers: HashMap<LayerId, PerLayerState>,

    pub tooltips: TooltipPassState,

    pub root_ui_available_rect: Option<Rect>,

    pub root_ui_min_rect: Option<Rect>,

    pub scroll_target: [Option<ScrollTarget>; 2],

    pub scroll_delta: (Vec2, style::ScrollAnimation),

    pub accesskit_state: Option<AccessKitPassState>,

    pub(crate) embedded_views: Vec<crate::embedded_view::EmbeddedViewShown>,

    pub highlight_next_pass: IdSet,

    #[cfg(debug_assertions)]
    pub debug_rect: Option<DebugRect>,

    #[cfg(debug_assertions)]
    pub(crate) widget_id_change_warning_exclusions: Vec<Rect>,
}

impl Default for PassState {
    fn default() -> Self {
        Self {
            used_ids: Default::default(),
            widgets: Default::default(),
            layers: Default::default(),
            tooltips: Default::default(),
            root_ui_available_rect: None,
            root_ui_min_rect: None,
            scroll_target: [None, None],
            scroll_delta: (Vec2::default(), style::ScrollAnimation::none()),
            accesskit_state: None,
            embedded_views: Vec::new(),
            highlight_next_pass: Default::default(),

            #[cfg(debug_assertions)]
            debug_rect: None,

            #[cfg(debug_assertions)]
            widget_id_change_warning_exclusions: Vec::new(),
        }
    }
}

impl PassState {
    pub(crate) fn begin_pass(&mut self) {
        profiling::function_scope!();
        let Self {
            used_ids,
            widgets,
            tooltips,
            layers,
            root_ui_available_rect,
            root_ui_min_rect,
            scroll_target,
            scroll_delta,
            accesskit_state,
            embedded_views,
            highlight_next_pass,

            #[cfg(debug_assertions)]
            debug_rect,

            #[cfg(debug_assertions)]
            widget_id_change_warning_exclusions,
        } = self;

        used_ids.clear();
        widgets.clear();
        tooltips.clear();
        layers.clear();
        *root_ui_available_rect = None;
        *root_ui_min_rect = None;
        *scroll_target = [None, None];
        *scroll_delta = Default::default();
        embedded_views.clear();

        #[cfg(debug_assertions)]
        {
            *debug_rect = None;
            widget_id_change_warning_exclusions.clear();
        }

        *accesskit_state = None;

        highlight_next_pass.clear();
    }
}
