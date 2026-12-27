
use emath::GuiRounding as _;

use crate::{
    Align, AsIdSalt, Context, CursorIcon, Frame, HighlightState, Id, IdSalt, InnerResponse,
    LayerId, Layout, Margin, NumExt as _, Order, Rangef, Rect, Response, Role, Sense, Stroke, Ui,
    UiBuilder, UiKind, UiStackInfo, Vec2, WidgetInfo, lerp,
};

fn animate_expansion(ctx: &Context, id: Id, is_expanded: bool) -> f32 {
    ctx.animate_bool_responsive(id, is_expanded)
}

fn resize_widget_id(id_source: Id) -> Id {
    id_source.with("__resize")
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct PanelState {
    #[cfg_attr(feature = "serde", serde(alias = "rect"))]
    pub outer_rect: Rect,
}

impl PanelState {
    pub fn load(ctx: &Context, bar_id: Id) -> Option<Self> {
        ctx.data_mut(|d| d.get_persisted(bar_id))
    }

    pub fn size(&self) -> Vec2 {
        self.outer_rect.size()
    }

    fn store(self, ctx: &Context, bar_id: Id) {
        ctx.data_mut(|d| d.insert_persisted(bar_id, self));
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ResizeState {
    min_outer_size: Option<f32>,

    last_dragged_pass: u64,
}

// ----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PanelSide {
    Left,
    Right,
    Top,
    Bottom,
}

impl PanelSide {
    fn axis(self) -> usize {
        match self {
            Self::Left | Self::Right => 0,
            Self::Top | Self::Bottom => 1,
        }
    }

    fn cross_axis(self) -> usize {
        1 - self.axis()
    }

    fn axis_unit(self) -> Vec2 {
        match self {
            Self::Left | Self::Right => Vec2::X,
            Self::Top | Self::Bottom => Vec2::Y,
        }
    }

    fn dir_vec2(self) -> Vec2 {
        self.sign() * self.axis_unit()
    }

    fn sign(self) -> f32 {
        match self {
            Self::Left | Self::Top => -1.0,
            Self::Right | Self::Bottom => 1.0,
        }
    }

    fn fixed_pos(self, rect: Rect) -> f32 {
        match self {
            Self::Left => rect.left(),
            Self::Right => rect.right(),
            Self::Top => rect.top(),
            Self::Bottom => rect.bottom(),
        }
    }

    fn resize_pos(self, rect: Rect) -> f32 {
        match self {
            Self::Left => rect.right(),
            Self::Right => rect.left(),
            Self::Top => rect.bottom(),
            Self::Bottom => rect.top(),
        }
    }

    fn resize_margin(self, mut margin: Margin) -> i8 {
        *self.resize_margin_mut(&mut margin)
    }

    fn resize_margin_mut(self, margin: &mut Margin) -> &mut i8 {
        match self {
            Self::Left => &mut margin.right,
            Self::Right => &mut margin.left,
            Self::Top => &mut margin.bottom,
            Self::Bottom => &mut margin.top,
        }
    }

    fn set_rect_size(self, rect: &mut Rect, size: f32) {
        match self {
            Self::Left => rect.max.x = rect.min.x + size,
            Self::Right => rect.min.x = rect.max.x - size,
            Self::Top => rect.max.y = rect.min.y + size,
            Self::Bottom => rect.min.y = rect.max.y - size,
        }
    }

    fn ui_kind(self) -> UiKind {
        match self {
            Self::Left => UiKind::LeftPanel,
            Self::Right => UiKind::RightPanel,
            Self::Top => UiKind::TopPanel,
            Self::Bottom => UiKind::BottomPanel,
        }
    }
}

// ----------------------------------------------------------------------------

#[must_use = "You should call .show()"]
pub struct Panel {
    side: PanelSide,

    id_salt: IdSalt,
    frame: Option<Frame>,
    resizable: bool,
    drag_to_open: bool,
    show_separator_line: bool,
    resize_line_stroke: Option<(Stroke, Stroke)>,

    default_outer_size: Option<f32>,

    outer_size_range: Rangef,

    slide_fraction: f32,

    resize_id_source: Option<Id>,

    collapse_threshold: Option<f32>,
}

impl Panel {
    pub fn left(id_salt: impl AsIdSalt) -> Self {
        Self::new(PanelSide::Left, id_salt)
    }

    pub fn right(id_salt: impl AsIdSalt) -> Self {
        Self::new(PanelSide::Right, id_salt)
    }

    pub fn top(id_salt: impl AsIdSalt) -> Self {
        Self::new(PanelSide::Top, id_salt).resizable(false)
    }

    pub fn bottom(id_salt: impl AsIdSalt) -> Self {
        Self::new(PanelSide::Bottom, id_salt).resizable(false)
    }

    fn new(side: PanelSide, id_salt: impl AsIdSalt) -> Self {
        let default_outer_size: Option<f32> = match side {
            PanelSide::Left | PanelSide::Right => Some(200.0),
            PanelSide::Top | PanelSide::Bottom => None,
        };

        let outer_size_range: Rangef = match side {
            PanelSide::Left | PanelSide::Right => Rangef::new(96.0, f32::INFINITY),
            PanelSide::Top | PanelSide::Bottom => Rangef::new(20.0, f32::INFINITY),
        };

        Self {
            side,
            id_salt: IdSalt::new(id_salt),
            frame: None,
            resizable: true,
            drag_to_open: true,
            show_separator_line: true,
            resize_line_stroke: None,
            default_outer_size,
            outer_size_range,
            slide_fraction: 1.0,
            resize_id_source: None,
            collapse_threshold: None,
        }
    }

    #[inline]
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    #[inline]
    pub fn drag_to_open(mut self, drag_to_open: bool) -> Self {
        self.drag_to_open = drag_to_open;
        self
    }

    #[inline]
    pub fn show_separator_line(mut self, show_separator_line: bool) -> Self {
        self.show_separator_line = show_separator_line;
        self
    }

    #[inline]
    pub fn resize_line_stroke(mut self, idle: Stroke, interactive: Stroke) -> Self {
        self.resize_line_stroke = Some((idle, interactive));
        self
    }

    #[inline]
    pub fn default_size(mut self, default_size: f32) -> Self {
        self.default_outer_size = Some(default_size);
        self.outer_size_range = Rangef::new(
            self.outer_size_range.min.at_most(default_size),
            self.outer_size_range.max.at_least(default_size),
        );
        self
    }

    #[inline]
    pub fn min_size(mut self, min_size: f32) -> Self {
        self.outer_size_range = Rangef::new(min_size, self.outer_size_range.max.at_least(min_size));
        self
    }

    #[inline]
    pub fn max_size(mut self, max_size: f32) -> Self {
        self.outer_size_range = Rangef::new(self.outer_size_range.min.at_most(max_size), max_size);
        self
    }

    #[inline]
    pub fn size_range(mut self, size_range: impl Into<Rangef>) -> Self {
        let size_range = size_range.into();
        self.default_outer_size = self
            .default_outer_size
            .map(|default_size| clamp_to_range(default_size, size_range));
        self.outer_size_range = size_range;
        self
    }

    #[inline]
    pub fn exact_size(mut self, size: f32) -> Self {
        self.default_outer_size = Some(size);
        self.outer_size_range = Rangef::point(size);
        self
    }

    #[inline]
    pub fn frame(mut self, frame: Frame) -> Self {
        self.frame = Some(frame);
        self
    }
}

// Public showing methods
impl Panel {
    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        self.show_inside_dyn(ui, None, Box::new(add_contents))
    }

    #[deprecated = "Renamed to `show`"]
    pub fn show_inside<R>(
        self,
        ui: &mut Ui,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R> {
        self.show(ui, add_contents)
    }

    pub fn show_collapsible<R>(
        self,
        ui: &mut Ui,
        is_expanded: &mut bool,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> Option<InnerResponse<R>> {
        let how_expanded = animate_expansion(ui, self.id(ui).with("animation"), *is_expanded);

        if how_expanded == 0.0 {
            // Panel is fully closed, but we still leave a grab handle at its fixed
            // edge so the user can drag it back open.
            if self.resizable && self.drag_to_open {
                self.collapsed_resize_handle(ui, is_expanded);
            }

            // Make sure the ids of the next widgets are the same whether we show the panel or not:
            ui.skip_ahead_auto_ids(1);
            return None;
        }

        // Don't lose the drag during the slide-back-open animation:
        let drag_in_progress = ui
            .read_response(self.resize_id(ui))
            .is_some_and(|r| r.dragged());

        let panel = if how_expanded < 1.0 {
            if drag_in_progress {
                // Mid-animation but the user is dragging — keep resize live so the
                // drag-to-reopen gesture flows straight into a normal resize.
                self.with_slide_fraction(how_expanded)
            } else {
                self.with_slide_fraction(how_expanded).resizable(false) // avoid flicker when the handle moved under the pointer during the animation
            }
        } else {
            self
        };

        Some(panel.show_inside_dyn(ui, Some(is_expanded), Box::new(add_contents)))
    }

    #[deprecated = "Renamed to `show_collapsible`"]
    pub fn show_animated_inside<R>(
        self,
        ui: &mut Ui,
        mut is_expanded: bool,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> Option<InnerResponse<R>> {
        self.show_collapsible(ui, &mut is_expanded, add_contents)
    }

    pub fn show_switched<R>(
        ui: &mut Ui,
        is_expanded: &mut bool,
        collapsed_panel: Self,
        expanded_panel: Self,
        add_contents: impl FnOnce(&mut Ui, bool) -> R,
    ) -> InnerResponse<R> {
        debug_assert!(
            collapsed_panel.id_salt != expanded_panel.id_salt,
            "show_switched: the collapsed and expanded panels must have distinct ids \
             (their persisted sizes are stored per-id, and sharing one id would let the collapsed \
             size overwrite the expanded size)."
        );
        // Share one resize-handle widget across the collapsed and expanded panels
        // by routing both through the expanded panel's id. A drag that starts on
        // either panel survives the swap to the other view.
        let resize_id_source = expanded_panel.id(ui);
        // Drag-to-collapse fires when the drag crosses the collapsed panel's
        // size, so the swap lines up with the visual size at that moment.
        let collapse_threshold = collapsed_panel.outer_size(ui);

        // Is the resize handle currently being dragged?
        let drag_in_progress = ui
            .read_response(resize_widget_id(resize_id_source))
            .is_some_and(|r| r.dragged());

        let animation_id = expanded_panel.id(ui).with("animation");
        let how_expanded = animate_expansion(ui, animation_id, *is_expanded);

        // When expanding, the user sees the expanded content the moment animation starts.
        // When collapsing, keep showing the expanded content until past the midpoint,
        // then swap to the collapsed content for the rest of the slide-out.
        let show_expanded_contents = *is_expanded || 0.5 < how_expanded;

        if how_expanded == 0.0 {
            // Fully collapsed. The collapsed panel registers the shared resize
            // widget so drag-to-expand works, and `is_expanded` is flipped to
            // `true` when the user drags past its `max_size`.
            collapsed_panel
                .with_resize_id_source(resize_id_source)
                .show_inside_dyn(
                    ui,
                    Some(is_expanded),
                    Box::new(|ui| add_contents(ui, false)),
                )
        } else {
            let expanded_panel = expanded_panel.with_collapse_threshold(collapse_threshold);
            let panel = if how_expanded < 1.0 {
                // Animate the visible size from collapsed_size to expanded_size,
                // so the slide picks up where the collapsed panel left off.
                let expanded_size = if drag_in_progress {
                    // During a drag the pointer sets the size, clamped to `min_size`
                    // — so that, not the (stale) persisted size, is where the slide
                    // meets the collapsed panel, whether opening or closing. Get it
                    // wrong and the panel jumps the gap between the two sizes in one
                    // frame.
                    let min_outer_size = ui
                        .data_mut(|d| d.get_temp::<ResizeState>(expanded_panel.id(ui)))
                        .and_then(|s| {
                            (s.last_dragged_pass + 1 == ui.ctx().cumulative_pass_nr())
                                .then_some(s.min_outer_size)
                                .flatten()
                        })
                        .unwrap_or(0.0);
                    expanded_panel
                        .outer_size_range
                        .min
                        .at_least(collapse_threshold)
                        .at_least(min_outer_size)
                } else {
                    expanded_panel.outer_size(ui)
                };
                let visible_size = lerp(collapse_threshold..=expanded_size, how_expanded);
                let slide_fraction = if 0.0 < expanded_size {
                    visible_size / expanded_size
                } else {
                    1.0
                };
                let panel = expanded_panel.with_slide_fraction(slide_fraction);
                // Keep the resize handle live during the slide if the drag is
                // ongoing — otherwise disabling it would kill the gesture.
                if drag_in_progress {
                    panel
                } else {
                    panel.resizable(false) // avoid flicker when the handle moved under the pointer during the animation
                }
            } else {
                expanded_panel
            };
            // Pass `is_expanded` so dragging the resize handle past the
            // collapsed panel's size collapses to `collapsed_panel`.
            panel.show_inside_dyn(
                ui,
                Some(is_expanded),
                Box::new(|ui| add_contents(ui, show_expanded_contents)),
            )
        }
    }

    #[deprecated = "Renamed to `show_switched`"]
    pub fn show_animated_between_inside<R>(
        ui: &mut Ui,
        is_expanded: bool,
        collapsed_panel: Self,
        expanded_panel: Self,
        add_contents: impl FnOnce(&mut Ui, f32) -> R,
    ) -> InnerResponse<R> {
        let mut is_expanded = is_expanded;
        Self::show_switched(
            ui,
            &mut is_expanded,
            collapsed_panel,
            expanded_panel,
            |ui, expanded| add_contents(ui, if expanded { 1.0 } else { 0.0 }),
        )
    }
}

// Private methods to support the various show methods
impl Panel {
    fn show_inside_dyn<'c, R>(
        mut self,
        parent_ui: &mut Ui,
        mut is_expanded: Option<&mut bool>,
        add_contents: Box<dyn FnOnce(&mut Ui) -> R + 'c>,
    ) -> InnerResponse<R> {
        let side = self.side;
        let id = self.id(parent_ui);
        let resizable = self.resizable;
        let show_separator_line = self.show_separator_line;
        // Copied out before `is_expanded` is handed to the resize logic below.
        let is_expanded_now = is_expanded.as_deref().copied();

        let available_rect = parent_ui.available_rect_before_wrap();

        {
            // Never overflow out parent's available width:
            self.outer_size_range = self.outer_size_range.as_positive();
            self.outer_size_range.max = f32::min(
                self.outer_size_range.max,
                available_rect.size_along(side.axis()),
            );
        }

        let frame = self.resolve_frame(parent_ui);

        // We are NEVER allowed to overflow over this.
        // If we do, we do so by clipping the contents,
        // without reporting that extra size to the parent!
        let max_rect = {
            let mut max_rect = available_rect;
            self.side
                .set_rect_size(&mut max_rect, self.outer_size_range.max);
            max_rect
        };

        let mut outer_size = self
            .outer_size(parent_ui)
            .at_most(available_rect.size_along(self.side.axis()));

        let mut outer_rect = {
            let mut outer_rect = available_rect;
            self.side.set_rect_size(&mut outer_rect, outer_size);
            outer_rect
        };

        // Check for duplicate id
        parent_ui.check_for_id_clash(id, outer_rect, "Panel");

        let pass_nr = parent_ui.ctx().cumulative_pass_nr();
        let mut resize_state = parent_ui
            .data_mut(|d| d.get_temp::<ResizeState>(id))
            .unwrap_or_default();
        if resize_state.last_dragged_pass + 1 != pass_nr {
            resize_state.min_outer_size = None;
        }

        let is_animating = 0.0 < self.slide_fraction && self.slide_fraction < 1.0;

        // True iff the user is currently dragging the resize handle (set in the block below).
        let mut resize_drag_in_progress = false;
        let mut needs_sizing_pass = false;
        let mut clip_outer_size = outer_size;

        if resizable {
            // Resolve the resize interaction first to avoid frame latency in the resize.
            // We also recompute the size on the release frame (`drag_stopped`) so the
            // released size gets persisted into [`PanelState`] — without this the
            // store-skipped-during-drag rule would leave the stored size at the
            // pre-drag value.
            let resize_id = self.resize_id(parent_ui);
            let resize_response = parent_ui.read_response(resize_id);

            // Double-click on the resize edge toggles `*is_expanded` for the
            // animated entry points (`show_collapsible` / `show_switched`).
            if let Some(resize_response) = resize_response.as_ref()
                && resize_response.double_clicked()
                && let Some(is_expanded) = is_expanded.as_deref_mut()
            {
                *is_expanded = !*is_expanded;
            }

            let axis = side.axis();
            let available_size = available_rect.size_along(axis);

            // The size the user asked for, before clamping. Either from a pointer drag…
            let raw_outer_size = if let Some(resize_response) = resize_response
                && (resize_response.dragged() || resize_response.drag_stopped())
                && let Some(pointer) = resize_response.interact_pointer_pos()
            {
                resize_drag_in_progress = resize_response.dragged();
                // Signed distance from the fixed edge to the pointer along the
                // panel's axis. Going past the fixed edge yields a negative size,
                // which `clamp_to_range` then snaps up to `min` — DON'T use
                // `.abs()` here, that would mirror the drag and spuriously
                // trigger drag-to-expand once the pointer crosses the edge.
                Some(-side.sign() * (pointer[axis] - side.fixed_pos(outer_rect)))
            } else {
                // …or from assistive technologies (AccessKit `Increment`/`Decrement`/`SetValue`
                // on the resize handle). Both go through the same clamping and
                // collapse/expand logic below.
                // https://github.com/emilk/egui/issues/8557
                self.accesskit_resize_request(parent_ui, resize_id, outer_size, available_size)
            };

            if let Some(raw_outer_size) = raw_outer_size {
                needs_sizing_pass = resize_drag_in_progress
                    && !is_animating
                    && resize_state.min_outer_size.is_none();

                let prev_outer_size = outer_size;
                let min_outer_size = resize_state
                    .min_outer_size
                    .unwrap_or(0.0)
                    .at_least(self.outer_size_range.min);
                let size_range = Rangef::new(min_outer_size, self.outer_size_range.max);
                outer_size = if needs_sizing_pass {
                    parent_ui.ctx().request_discard("Panel resize sizing pass");
                    self.outer_size_range.min.at_most(available_size)
                } else {
                    clamp_to_range(raw_outer_size, size_range).at_most(available_size)
                };
                side.set_rect_size(&mut outer_rect, outer_size);

                // If we don't yet have a measured `min_outer_size` (e.g. during the sizing pass
                // when `max_passes == 1`, or on an AccessKit resize), keep the clip rect at least
                // as large as `prev_outer_size` so unshrinkable contents aren't clipped.
                clip_outer_size = if resize_state.min_outer_size.is_some() {
                    outer_size
                } else {
                    outer_size.at_least(prev_outer_size)
                };

                if !needs_sizing_pass && let Some(is_expanded) = is_expanded {
                    // Drag-to-collapse: shrink past the threshold → close.
                    // The threshold defaults to `min_size`, but
                    // `show_switched` overrides it to the
                    // collapsed panel's size so the swap happens exactly when
                    // the drag visually crosses the collapsed size.
                    // Use `raw_outer_size` (pre-clamp) so a tight `exact_size`
                    // panel can still detect inward overshoot.
                    let collapse_threshold =
                        self.collapse_threshold.unwrap_or(self.outer_size_range.min);
                    if raw_outer_size < collapse_threshold && raw_outer_size < prev_outer_size {
                        *is_expanded = false;
                    }
                    // Drag-to-expand: pointer pulled outward past `max_size` → open.
                    // Triggers when this panel is acting as the collapsed view of
                    // `show_switched`, with `resize_id_source` set
                    // to the expanded panel's id. `raw_outer_size` is required
                    // because `outer_size` is clamped to `max` and would never
                    // exceed it (so `exact_size` panels couldn't otherwise expand).
                    if self.outer_size_range.max < raw_outer_size {
                        *is_expanded = true;
                    }
                }
            }
        }

        // NOTE(shark98): This must be **after** the resizable preparation, as the size
        // may change and round_ui() uses the size.
        outer_rect = outer_rect.round_ui();

        // Slide animation: translate the panel off-screen toward its fixed edge.
        // When `slide_fraction == 1.0` this is a no-op.
        let slide_distance = (1.0 - self.slide_fraction) * outer_size;
        let shifted_outer_rect = if slide_distance == 0.0 {
            outer_rect
        } else {
            outer_rect
                .translate(slide_distance * side.dir_vec2())
                .round_ui()
        };

        // The portion of the panel actually visible inside the parent's available area.
        // The parent only allocates this much; neighbors follow the slide.
        let visible_outer_rect = shifted_outer_rect.intersect(max_rect);
        let clip_rect = if slide_distance == 0.0 && outer_size < clip_outer_size {
            let mut clip_rect = available_rect;
            side.set_rect_size(&mut clip_rect, clip_outer_size);
            clip_rect.round_ui().intersect(max_rect)
        } else {
            visible_outer_rect
        };

        let mut ui_builder = UiBuilder::new()
            .id_salt(id)
            .ui_stack_info(UiStackInfo::new(side.ui_kind()))
            .max_rect(shifted_outer_rect)
            .layout(Layout::top_down(Align::Min));
        if needs_sizing_pass {
            ui_builder = ui_builder.sizing_pass();
        }
        let mut panel_ui = parent_ui.new_child(ui_builder);
        panel_ui.expand_to_include_rect(shifted_outer_rect);
        // Hides the off-screen part during a slide; also prevents overflow (#4475).
        // Intersected with the parent's clip rect so a tighter clip (for instance, from window
        // collapse) isn't overridden.
        panel_ui.shrink_clip_rect(clip_rect);

        let axis = side.axis();
        let panel_axis_min =
            (self.outer_size_range.min - frame.total_margin().sum()[axis]).at_least(0.0);
        let mut inner_response = frame.show(&mut panel_ui, |content_ui| {
            // Make sure the frame fills the cross-axis fully:
            let cross_axis_size = content_ui.max_rect().size_along(side.cross_axis());
            if axis == 0 {
                content_ui.set_min_height(cross_axis_size);
                content_ui.set_min_width(panel_axis_min);
            } else {
                content_ui.set_min_width(cross_axis_size);
                content_ui.set_min_height(panel_axis_min);
            }

            add_contents(content_ui)
        });

        if self.outer_size_range.max < inner_response.response.rect.size_along(axis) {
            self.side
                .set_rect_size(&mut inner_response.response.rect, self.outer_size_range.max);
        }

        // `Frame::show` returns the panel's (shifted) _outer_ rect, including margin & border.
        let shifted_outer_rect = inner_response.response.rect;
        let visible_outer_rect = shifted_outer_rect.intersect(max_rect);

        {
            let mut cursor = parent_ui.cursor();
            match side {
                PanelSide::Left | PanelSide::Top => {
                    cursor.min[axis] = visible_outer_rect.max[axis];
                }
                PanelSide::Right | PanelSide::Bottom => {
                    cursor.max[axis] = visible_outer_rect.min[axis];
                }
            }
            parent_ui.set_cursor(cursor);
        }

        parent_ui.expand_to_include_rect(visible_outer_rect);

        let resize_highlight = if resizable {
            // Now we do the actual resize interaction, on top of all the contents,
            // otherwise its input could be eaten by the contents, e.g. a
            // `ScrollArea` on either side of the panel boundary.
            let resize_response = self.resize_panel(
                shifted_outer_rect,
                available_rect,
                is_expanded_now,
                parent_ui,
            );
            HighlightState::from(&resize_response)
        } else {
            HighlightState::Idle
        };

        if needs_sizing_pass {
            resize_state.min_outer_size = Some(shifted_outer_rect.size_along(axis));
        }
        if resize_drag_in_progress {
            resize_state.last_dragged_pass = pass_nr;
        } else {
            resize_state.min_outer_size = None;
        }
        parent_ui.data_mut(|d| d.insert_temp(id, resize_state));

        if resize_highlight != HighlightState::Idle {
            let min_outer_size = resize_state
                .min_outer_size
                .unwrap_or(0.0)
                .at_least(self.outer_size_range.min);
            parent_ui.set_cursor_icon(self.cursor_icon(outer_size, min_outer_size));
        }

        if !resize_drag_in_progress && !is_animating || PanelState::load(parent_ui, id).is_none() {
            // We skip stoing state during a drag, so that the
            // stored size reflects the panel's pre-drag size.
            // This is so that drag-to-close followed by a drag-to-reopen restores the original size.

            // Skipping when `!persist_state` keeps interpolated sizes (set by the
            // collapse animation in `show_switched`) from polluting the panel's
            // natural persisted size.

            // Finally, we always store the state if it's not already stored,
            // so we get a good estimate for the final size when first expanding a panel.

            PanelState {
                outer_rect: shifted_outer_rect,
            }
            .store(parent_ui, id);
        }

        // The highlight follows the pointer all the way down to zero size, where
        // `collapsed_resize_handle` picks it straight up again — so the user never
        // loses sight of the edge they are dragging. The dim idle separator does
        // get hidden once the panel is mostly slid off, since there it would just
        // be a stray dash hovering near the parent edge.
        let idle_stroke = if show_separator_line && 0.01 < self.slide_fraction {
            // TODO(emilk): distinguish resizable from non-resizable
            parent_ui.style().visuals.widgets.noninteractive.bg_stroke // dim
        } else {
            Stroke::NONE
        };
        let stroke = match self.resize_line_stroke {
            // Serein: caller-supplied strokes; see [`Self::resize_line_stroke`].
            // Idle still honours `show_separator_line`/`slide_fraction`, like the stock
            // `idle_stroke` above, so opting out of the separator (e.g. over a window
            // background image) hides the line until hover/drag.
            Some((_, interactive)) if resize_highlight != HighlightState::Idle => interactive,
            Some((idle, _)) if show_separator_line && 0.01 < self.slide_fraction => idle,
            Some(_) => Stroke::NONE,
            None => parent_ui.resize_line_stroke(
                self.resize_id(parent_ui),
                resize_highlight,
                idle_stroke,
            ),
        };
        if 0.0 < stroke.width {
            // Nudged inward, to keep the line inside the panel's own (shifted)
            // rect: `parent_ui`'s painter sits below the panels that come after
            // this one, so anything drawn past the fixed edge is covered by them.
            // TODO(emilk): draw line on top of all panels in this ui when https://github.com/emilk/egui/issues/1516 is done

            // The line goes just _outside_ the frame's outline, in the room `resolve_frame`
            // reserved for it in the outer margin, i.e.:
            //
            // contents | `inner_margin` | outline | separator line | `outer_margin`
            let outer_margin = f32::from(side.resize_margin(frame.outer_margin));
            let outline_edge = side.resize_pos(shifted_outer_rect) + side.sign() * outer_margin;
            let line_pos = outline_edge - 0.5 * side.sign() * stroke.width;
            let cross_range = shifted_outer_rect.range_along(side.cross_axis());
            if axis == 0 {
                parent_ui.painter().vline(line_pos, cross_range, stroke);
            } else {
                parent_ui.painter().hline(cross_range, line_pos, stroke);
            }
        }

        inner_response
    }

    fn resize_id(&self, parent_ui: &Ui) -> Id {
        resize_widget_id(self.resize_id_source.unwrap_or_else(|| self.id(parent_ui)))
    }

    fn id(&self, parent_ui: &Ui) -> Id {
        parent_ui.scope_id().with_salt(self.id_salt)
    }

    fn resolve_frame(&self, ui: &Ui) -> Frame {
        let mut frame = self
            .frame
            .unwrap_or_else(|| Frame::side_top_panel(ui.style()));

        if self.show_separator_line {
            // Reserve room for the separator line in the frame's _outer_ margin, so the line
            // lands just outside the frame's outline instead of painting on top of it:
            //
            // contents | `inner_margin` | outline | separator line | `outer_margin`
            //
            // We deliberately don't do this for a `resizable` panel that has opted out of the
            // separator line: the line it shows while hovered/dragged is a transient affordance,
            // and reserving room for it would leave a permanently visible gap.
            let widgets = &ui.style().visuals.widgets;
            let stroke_width = widgets.noninteractive.bg_stroke.width.round() as i8;

            let margin_side = self.side.resize_margin_mut(&mut frame.outer_margin);
            *margin_side = (*margin_side).saturating_add(stroke_width);
        }

        frame
    }

    fn collapsed_resize_handle(&self, ui: &Ui, is_expanded: &mut bool) {
        let side = self.side;
        let axis = side.axis();

        let available_rect = ui.available_rect_before_wrap();
        let fixed_edge_pos = side.fixed_pos(available_rect);
        let cross_range = available_rect.range_along(side.cross_axis());

        // The strip lies just _inside_ the fixed edge, so it never reaches
        // outside the area the panel is allowed to occupy.
        let mut resize_rect = if axis == 0 {
            Rect::from_x_y_ranges(Rangef::point(fixed_edge_pos), cross_range)
        } else {
            Rect::from_x_y_ranges(cross_range, Rangef::point(fixed_edge_pos))
        };
        side.set_rect_size(
            &mut resize_rect,
            ui.style().interaction.resize_grab_radius_side,
        );

        let resize_id = self.resize_id(ui);
        let response = ui.interact(resize_rect, resize_id, Sense::click_and_drag());

        // Let assistive technologies pull the panel open, mirroring the
        // drag-to-expand gesture below: the collapsed panel has size zero,
        // and asking for any positive size opens it.
        // https://github.com/emilk/egui/issues/8557
        let available_size = available_rect.size_along(axis);
        self.declare_accesskit_resize_handle(
            ui,
            &response,
            0.0,
            Rangef::new(0.0, self.outer_size_range.max),
            available_size,
        );
        if let Some(requested_size) =
            self.accesskit_resize_request(ui, resize_id, 0.0, available_size)
            && 0.0 < requested_size
        {
            *is_expanded = true;
        }

        if response.double_clicked() {
            *is_expanded = true;
        }

        if response.hovered() || response.dragged() {
            // Advertise that the panel can be pulled out. Also keeps the resize
            // cursor for a drag that started before the panel closed, instead of
            // snapping back to the default mid-gesture.
            ui.set_cursor_icon(self.cursor_icon(0.0, self.outer_size_range.min));
        }

        if response.dragged()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            // Signed distance from the fixed edge to the pointer along the panel's
            // axis. Only counts as "pulled outward" while positive — going past the
            // fixed edge gives a negative value, NOT a mirrored positive one (no
            // `.abs()`), so dragging past the screen edge can't spuriously reopen.
            //
            // We require the full minimum size, so the panel never jumps ahead of
            // the pointer: it opens exactly when the drag reaches the size it will
            // open at, and follows the pointer from there.
            let dragged_size = -side.sign() * (pointer[axis] - fixed_edge_pos);
            if self.outer_size_range.min < dragged_size {
                *is_expanded = true;
            }
        }

        // Invisible until hovered, so the handle doesn't read as a stray line at
        // the edge of the screen. A caller stroke follows the same rule: the
        // interactive stroke only, and only while hovered or dragged; the
        // `show_separator_line` opt-out does not apply (there is no idle line
        // to suppress, and the handle itself is invisible until hovered).
        let stroke = match self.resize_line_stroke {
            Some((_, interactive))
                if matches!(
                    HighlightState::from(&response),
                    HighlightState::Hovered | HighlightState::Active
                ) =>
            {
                interactive
            }
            Some(_) => Stroke::NONE,
            None => ui.resize_line_stroke(resize_id, HighlightState::from(&response), Stroke::NONE),
        };
        if 0.0 < stroke.width {
            // The collapsed panel occupies no space of its own, so the line has to
            // go _inside_ the area the following panels use — which means painting
            // in a layer above them, or they would cover it.
            // TODO(emilk): use the panel's own layer once https://github.com/emilk/egui/issues/1516 is done
            let painter = ui
                .ctx()
                .layer_painter(LayerId::new(Order::Middle, resize_id))
                .with_clip_rect(resize_rect);

            // Nudge the line inward so it isn't half-clipped by the edge.
            let line_pos = fixed_edge_pos - 0.5 * side.sign() * stroke.width;
            if axis == 0 {
                painter.vline(line_pos, cross_range, stroke);
            } else {
                painter.hline(cross_range, line_pos, stroke);
            }
        }
    }

    fn outer_size(&self, ui: &Ui) -> f32 {
        let axis = self.side.axis();
        let raw = if let Some(state) = PanelState::load(ui, self.id(ui)) {
            state.outer_rect.size_along(axis)
        } else if let Some(default_outer_size) = self.default_outer_size {
            default_outer_size
        } else {
            let frame = self.resolve_frame(ui);
            ui.style().spacing.interact_size[axis] + frame.total_margin().sum()[axis]
        };
        clamp_to_range(raw, self.outer_size_range)
    }

    fn resize_panel(
        &self,
        outer_rect: Rect,
        available_rect: Rect,
        is_expanded: Option<bool>,
        ui: &Ui,
    ) -> Response {
        let resize_pos = self.side.resize_pos(outer_rect);
        let panel_axis_range = Rangef::point(resize_pos);
        let cross_range = outer_rect.range_along(self.side.cross_axis());
        let (resize_x, resize_y) = if self.side.axis() == 0 {
            (panel_axis_range, cross_range)
        } else {
            (cross_range, panel_axis_range)
        };
        let amount = ui.style().interaction.resize_grab_radius_side * self.side.axis_unit();

        // Use `resize_id_source` so collapsed/expanded panels in
        // `show_switched` share one resize widget.
        let resize_id = self.resize_id(ui);
        let resize_rect = Rect::from_x_y_ranges(resize_x, resize_y).expand2(amount);
        let response = ui.interact(resize_rect, resize_id, Sense::click_and_drag());

        // Expose the resize handle to assistive technologies:
        // https://github.com/emilk/egui/issues/8557
        let axis = self.side.axis();
        let available_size = available_rect.size_along(axis);
        // The sizes the user can actually reach. Beyond `outer_size_range`,
        // an expanded panel can be collapsed (size zero), and a collapsed panel
        // can be expanded (drag-to-expand in `show_switched`).
        let reachable = Rangef::new(
            if is_expanded == Some(true) {
                0.0
            } else {
                self.outer_size_range.min
            },
            if is_expanded == Some(false) {
                available_size
            } else {
                self.outer_size_range.max
            },
        );
        self.declare_accesskit_resize_handle(
            ui,
            &response,
            outer_rect.size_along(axis),
            reachable,
            available_size,
        );

        response
    }

    fn declare_accesskit_resize_handle(
        &self,
        ui: &Ui,
        response: &Response,
        outer_size: f32,
        reachable: Rangef,
        available_size: f32,
    ) {
        let axis = self.side.axis();
        let available_size = available_size.max(1.0);
        let as_fraction = |size: f32| f64::from((size / available_size).clamp(0.0, 1.0));

        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::Splitter, ui.is_enabled(), "Resize panel");
            info.value = Some(as_fraction(outer_size));
            info
        });

        ui.ctx().accesskit_node_builder(response.id, |node| {
            // The divider of a left/right panel is a vertical splitter, and vice versa.
            node.set_orientation(if axis == 0 {
                accesskit::Orientation::Vertical
            } else {
                accesskit::Orientation::Horizontal
            });
            node.set_min_numeric_value(as_fraction(reachable.min));
            node.set_max_numeric_value(as_fraction(reachable.max));
            node.set_numeric_value_step(as_fraction(ui.style().spacing.interact_size[axis]));
            node.add_action(accesskit::Action::SetValue);
            if outer_size < reachable.max {
                node.add_action(accesskit::Action::Increment);
            }
            if reachable.min < outer_size {
                node.add_action(accesskit::Action::Decrement);
            }
        });
    }

    fn accesskit_resize_request(
        &self,
        ui: &Ui,
        resize_id: Id,
        outer_size: f32,
        available_size: f32,
    ) -> Option<f32> {
        let steps = ui.input(|input| {
            input.num_accesskit_action_requests(resize_id, accesskit::Action::Increment) as f32
                - input.num_accesskit_action_requests(resize_id, accesskit::Action::Decrement)
                    as f32
        });
        let set_fraction = crate::widgets::accesskit_set_value_request(ui, resize_id);

        if steps == 0.0 && set_fraction.is_none() {
            return None;
        }

        let base_size = match set_fraction {
            Some(fraction) => fraction.clamp(0.0, 1.0) as f32 * available_size,
            None => outer_size,
        };
        let step_size = ui.style().spacing.interact_size[self.side.axis()];
        Some(base_size + steps * step_size)
    }

    fn cursor_icon(&self, outer_size: f32, min_outer_size: f32) -> CursorIcon {
        // When this panel is the collapsed view of `show_switched`
        // (`resize_id_source` is set), dragging past `max_size` triggers
        // drag-to-expand — so the user can always grow further. Treat the cap
        // as `INFINITY` for cursor purposes, otherwise we'd advertise
        // "can only shrink" while sitting on a drag-to-expand affordance.
        let can_drag_to_expand = self.resize_id_source.is_some();
        let max_for_cursor = if can_drag_to_expand {
            f32::INFINITY
        } else {
            self.outer_size_range.max
        };

        if outer_size <= min_outer_size {
            // Can only grow (toward the resizable side):
            match self.side {
                PanelSide::Left => CursorIcon::ResizeEast,
                PanelSide::Right => CursorIcon::ResizeWest,
                PanelSide::Top => CursorIcon::ResizeSouth,
                PanelSide::Bottom => CursorIcon::ResizeNorth,
            }
        } else if outer_size < max_for_cursor {
            if self.side.axis() == 0 {
                CursorIcon::ResizeHorizontal
            } else {
                CursorIcon::ResizeVertical
            }
        } else {
            // Can only shrink (toward the fixed side):
            match self.side {
                PanelSide::Left => CursorIcon::ResizeWest,
                PanelSide::Right => CursorIcon::ResizeEast,
                PanelSide::Top => CursorIcon::ResizeNorth,
                PanelSide::Bottom => CursorIcon::ResizeSouth,
            }
        }
    }

    #[inline]
    fn with_slide_fraction(mut self, slide_fraction: f32) -> Self {
        self.slide_fraction = slide_fraction;
        self
    }

    #[inline]
    fn with_resize_id_source(mut self, id: Id) -> Self {
        self.resize_id_source = Some(id);
        self
    }

    #[inline]
    fn with_collapse_threshold(mut self, threshold: f32) -> Self {
        self.collapse_threshold = Some(threshold);
        self
    }
}

// ----------------------------------------------------------------------------

#[must_use = "You should call .show()"]
#[derive(Default)]
pub struct CentralPanel {
    frame: Option<Frame>,
}

impl CentralPanel {
    pub fn no_frame() -> Self {
        Self {
            frame: Some(Frame::NONE),
        }
    }

    pub fn default_margins() -> Self {
        Self { frame: None }
    }

    #[inline]
    pub fn frame(mut self, frame: Frame) -> Self {
        self.frame = Some(frame);
        self
    }

    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        self.show_inside_dyn(ui, Box::new(add_contents))
    }

    #[deprecated = "Renamed to `show`"]
    pub fn show_inside<R>(
        self,
        ui: &mut Ui,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R> {
        self.show(ui, add_contents)
    }

    fn show_inside_dyn<'c, R>(
        self,
        ui: &mut Ui,
        add_contents: Box<dyn FnOnce(&mut Ui) -> R + 'c>,
    ) -> InnerResponse<R> {
        let Self { frame } = self;

        let outer_rect = ui.available_rect_before_wrap();
        let mut panel_ui = ui.new_child(
            UiBuilder::new()
                .ui_stack_info(UiStackInfo::new(UiKind::CentralPanel))
                .max_rect(outer_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        // If we overflow, don't do so visibly (#4475)
        // Intersected with the parent's clip rect so a tighter clip (for instance, from window
        // collapse) isn't overridden.
        panel_ui.shrink_clip_rect(outer_rect);

        let frame = frame.unwrap_or_else(|| Frame::central_panel(ui.style()));
        let response = frame.show(&mut panel_ui, |ui| {
            ui.expand_to_include_rect(ui.max_rect()); // Expand frame to include it all
            add_contents(ui)
        });

        // Use up space in the parent:
        ui.advance_cursor_after_rect(response.response.rect);

        response
    }
}

fn clamp_to_range(x: f32, range: Rangef) -> f32 {
    let range = range.as_positive();
    x.clamp(range.min, range.max)
}
