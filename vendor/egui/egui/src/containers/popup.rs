use core::iter::once;

use emath::{Align, Pos2, Rect, RectAlign, Vec2, vec2};

use crate::{
    Area, AreaState, Context, Frame, Id, InnerResponse, Key, LayerId, Layout, Order, Response,
    Sense, Ui, UiKind, UiStackInfo,
    containers::menu::{MenuConfig, MenuState, menu_style},
    style::StyleModifier,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupAnchor {
    ParentRect(Rect),

    Pointer,

    PointerFixed,

    Position(Pos2),
}

impl From<Rect> for PopupAnchor {
    fn from(rect: Rect) -> Self {
        Self::ParentRect(rect)
    }
}

impl From<Pos2> for PopupAnchor {
    fn from(pos: Pos2) -> Self {
        Self::Position(pos)
    }
}

impl From<&Response> for PopupAnchor {
    fn from(response: &Response) -> Self {
        // We use interact_rect so we don't show the popup relative to some clipped point
        let mut widget_rect = response.interact_rect;
        if let Some(to_global) = response.ctx.layer_transform_to_global(response.layer_id) {
            widget_rect = to_global * widget_rect;
        }
        Self::ParentRect(widget_rect)
    }
}

impl PopupAnchor {
    pub fn rect(self, popup_id: Id, ctx: &Context) -> Option<Rect> {
        match self {
            Self::ParentRect(rect) => Some(rect),
            Self::Pointer => ctx.pointer_hover_pos().map(Rect::from_pos),
            Self::PointerFixed => Popup::position_of_id(ctx, popup_id).map(Rect::from_pos),
            Self::Position(pos) => Some(Rect::from_pos(pos)),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum PopupCloseBehavior {
    #[default]
    CloseOnClick,

    CloseOnClickOutside,

    IgnoreClicks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetOpenCommand {
    Bool(bool),

    Toggle,
}

impl From<bool> for SetOpenCommand {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

enum OpenKind<'a> {
    Open,

    Closed,

    Bool(&'a mut bool),

    Memory { set: Option<SetOpenCommand> },
}

impl OpenKind<'_> {
    fn is_open(&self, popup_id: Id, ctx: &Context) -> bool {
        match self {
            OpenKind::Open => true,
            OpenKind::Closed => false,
            OpenKind::Bool(open) => **open,
            OpenKind::Memory { .. } => Popup::is_id_open(ctx, popup_id),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupKind {
    Popup,
    Tooltip,
    Menu,
}

impl PopupKind {
    pub fn order(self) -> Order {
        match self {
            Self::Tooltip => Order::Tooltip,
            Self::Menu | Self::Popup => Order::Foreground,
        }
    }
}

impl From<PopupKind> for UiKind {
    fn from(kind: PopupKind) -> Self {
        match kind {
            PopupKind::Popup => Self::Popup,
            PopupKind::Tooltip => Self::Tooltip,
            PopupKind::Menu => Self::Menu,
        }
    }
}

#[must_use = "Call `.show()` to actually display the popup"]
pub struct Popup<'a> {
    id: Id,
    ctx: Context,
    anchor: PopupAnchor,
    rect_align: RectAlign,
    alternative_aligns: Option<&'a [RectAlign]>,
    layer_id: LayerId,
    open_kind: OpenKind<'a>,
    close_behavior: PopupCloseBehavior,
    info: Option<UiStackInfo>,
    kind: PopupKind,

    gap: f32,

    width: Option<f32>,
    sizing_pass: bool,
    sense: Sense,
    interactable: bool,
    layout: Layout,
    frame: Option<Frame>,
    style: StyleModifier,
    anchor_widget: Option<Id>,
    accessibility_label: Option<String>,
}

impl<'a> Popup<'a> {
    pub fn new(id: Id, ctx: Context, anchor: impl Into<PopupAnchor>, layer_id: LayerId) -> Self {
        Self {
            id,
            ctx,
            anchor: anchor.into(),
            open_kind: OpenKind::Open,
            close_behavior: PopupCloseBehavior::default(),
            info: None,
            kind: PopupKind::Popup,
            layer_id,
            rect_align: RectAlign::BOTTOM_START,
            alternative_aligns: None,
            gap: 0.0,
            width: None,
            sizing_pass: false,
            sense: Sense::CLICK,
            interactable: true,
            layout: Layout::default(),
            frame: None,
            style: StyleModifier::default(),
            anchor_widget: None,
            accessibility_label: None,
        }
    }

    pub fn from_response(response: &Response) -> Self {
        Self::new(
            Self::default_response_id(response),
            response.ctx.clone(),
            response,
            response.layer_id,
        )
        .anchor_widget(response.id)
    }

    pub fn from_toggle_button_response(button_response: &Response) -> Self {
        Self::from_response(button_response)
            .open_memory(button_response.clicked().then_some(SetOpenCommand::Toggle))
    }

    pub fn menu(button_response: &Response) -> Self {
        Self::from_toggle_button_response(button_response)
            .kind(PopupKind::Menu)
            .layout(Layout::top_down_justified(Align::Min))
            .style(menu_style)
            .gap(0.0)
    }

    pub fn context_menu(response: &Response) -> Self {
        Self::menu(response)
            .open_memory(if response.secondary_clicked() {
                Some(SetOpenCommand::Bool(true))
            } else if response.clicked() {
                // Explicitly close the menu if the widget was clicked
                // Without this, the context menu would stay open if the user clicks the widget
                Some(SetOpenCommand::Bool(false))
            } else {
                None
            })
            .at_pointer_fixed()
    }

    #[inline]
    pub fn kind(mut self, kind: PopupKind) -> Self {
        self.kind = kind;
        self
    }

    #[inline]
    pub fn info(mut self, info: UiStackInfo) -> Self {
        self.info = Some(info);
        self
    }

    #[inline]
    pub fn align(mut self, position_align: RectAlign) -> Self {
        self.rect_align = position_align;
        self
    }

    #[inline]
    pub fn align_alternatives(mut self, alternatives: &'a [RectAlign]) -> Self {
        self.alternative_aligns = Some(alternatives);
        self
    }

    #[inline]
    pub fn open(mut self, open: bool) -> Self {
        self.open_kind = if open {
            OpenKind::Open
        } else {
            OpenKind::Closed
        };
        self
    }

    #[inline]
    pub fn open_memory(mut self, set_state: impl Into<Option<SetOpenCommand>>) -> Self {
        self.open_kind = OpenKind::Memory {
            set: set_state.into(),
        };
        self
    }

    #[inline]
    pub fn open_bool(mut self, open: &'a mut bool) -> Self {
        self.open_kind = OpenKind::Bool(open);
        self
    }

    #[inline]
    pub fn close_behavior(mut self, close_behavior: PopupCloseBehavior) -> Self {
        self.close_behavior = close_behavior;
        self
    }

    #[inline]
    pub fn at_pointer(mut self) -> Self {
        self.anchor = PopupAnchor::Pointer;
        self
    }

    #[inline]
    pub fn at_pointer_fixed(mut self) -> Self {
        self.anchor = PopupAnchor::PointerFixed;
        self
    }

    #[inline]
    pub fn at_position(mut self, position: Pos2) -> Self {
        self.anchor = PopupAnchor::Position(position);
        self
    }

    #[inline]
    pub fn anchor(mut self, anchor: impl Into<PopupAnchor>) -> Self {
        self.anchor = anchor.into();
        self
    }

    #[inline]
    pub fn anchor_widget(mut self, widget_id: Id) -> Self {
        self.anchor_widget = Some(widget_id);
        self
    }

    #[inline]
    pub fn accessible_name(mut self, name: impl Into<String>) -> Self {
        self.accessibility_label = Some(name.into());
        self
    }

    #[inline]
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    #[inline]
    pub fn frame(mut self, frame: Frame) -> Self {
        self.frame = Some(frame);
        self
    }

    #[inline]
    pub fn interactable(mut self, interactable: bool) -> Self {
        self.interactable = interactable;
        self
    }

    #[inline]
    pub fn sense(mut self, sense: Sense) -> Self {
        self.sense = sense;
        self
    }

    #[inline]
    pub fn layout(mut self, layout: Layout) -> Self {
        self.layout = layout;
        self
    }

    #[inline]
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    #[inline]
    pub fn sizing_pass(mut self, sizing_pass: bool) -> Self {
        self.sizing_pass = sizing_pass;
        self
    }

    #[inline]
    pub fn id(mut self, id: Id) -> Self {
        self.id = id;
        self
    }

    #[inline]
    pub fn style(mut self, style: impl Into<StyleModifier>) -> Self {
        self.style = style.into();
        self
    }

    pub fn ctx(&self) -> &Context {
        &self.ctx
    }

    pub fn get_anchor(&self) -> PopupAnchor {
        self.anchor
    }

    pub fn get_anchor_rect(&self) -> Option<Rect> {
        self.anchor.rect(self.id, &self.ctx)
    }

    pub fn get_popup_rect(&self) -> Option<Rect> {
        let size = self.get_expected_size();
        if let Some(size) = size {
            self.get_anchor_rect()
                .map(|anchor| self.get_best_align().align_rect(&anchor, size, self.gap))
        } else {
            None
        }
    }

    pub fn get_id(&self) -> Id {
        self.id
    }

    pub fn is_open(&self) -> bool {
        match &self.open_kind {
            OpenKind::Open => true,
            OpenKind::Closed => false,
            OpenKind::Bool(open) => **open,
            OpenKind::Memory { .. } => Self::is_id_open(&self.ctx, self.id),
        }
    }

    pub fn get_expected_size(&self) -> Option<Vec2> {
        AreaState::load(&self.ctx, self.id)?.size
    }

    pub fn get_best_align(&self) -> RectAlign {
        let expected_popup_size = self
            .get_expected_size()
            .unwrap_or_else(|| vec2(self.width.unwrap_or(0.0), 0.0));

        let Some(anchor_rect) = self.anchor.rect(self.id, &self.ctx) else {
            return self.rect_align;
        };

        RectAlign::find_best_align(
            #[expect(clippy::iter_on_empty_collections)]
            #[expect(clippy::or_fun_call)]
            core::iter::chain(
                once(self.rect_align),
                self.alternative_aligns
                    // Need the empty slice so the iters have the same type so we can unwrap_or
                    .map(|a| core::iter::chain(a.iter().copied(), [].iter().copied()))
                    .unwrap_or(core::iter::chain(
                        self.rect_align.symmetries().iter().copied(),
                        RectAlign::MENU_ALIGNS.iter().copied(),
                    )),
            ),
            self.ctx.content_rect(),
            anchor_rect,
            self.gap,
            expected_popup_size,
        )
        .unwrap_or_default()
    }

    pub fn show<R>(self, content: impl FnOnce(&mut Ui) -> R) -> Option<InnerResponse<R>> {
        let id = self.id;
        // When the popup was just opened with a click we don't want to immediately close it based
        // on the `PopupCloseBehavior`, so we need to remember if the popup was already open on
        // last frame. A convenient way to check this is to see if we have a response for the `Area`
        // from last frame:
        let was_open_last_frame = self.ctx.read_response(id).is_some();
        let mut just_opened = !was_open_last_frame;

        let hover_pos = self.ctx.pointer_hover_pos();
        if let OpenKind::Memory { set } = self.open_kind {
            match set {
                Some(SetOpenCommand::Bool(open)) => {
                    if open {
                        // E.g. a context menu reopened by a second secondary click.
                        just_opened = true;
                        match self.anchor {
                            PopupAnchor::PointerFixed => {
                                self.ctx.memory_mut(|mem| mem.open_popup_at(id, hover_pos));
                            }
                            _ => Popup::open_id(&self.ctx, id),
                        }
                    } else {
                        Self::close_id(&self.ctx, id);
                    }
                }
                Some(SetOpenCommand::Toggle) => {
                    Self::toggle_id(&self.ctx, id);
                }
                None => {
                    self.ctx.memory_mut(|mem| mem.keep_popup_open(id));
                }
            }
        }

        if !self.open_kind.is_open(self.id, &self.ctx) {
            return None;
        }

        let best_align = self.get_best_align();

        let Popup {
            id,
            ctx,
            anchor,
            open_kind,
            close_behavior,
            kind,
            info,
            layer_id,
            rect_align: _,
            alternative_aligns: _,
            gap,
            width,
            sizing_pass,
            sense,
            interactable,
            layout,
            frame,
            style,
            anchor_widget,
            accessibility_label,
        } = self;

        if kind != PopupKind::Tooltip {
            ctx.pass_state_mut(|fs| {
                fs.layers
                    .entry(layer_id)
                    .or_default()
                    .open_popups
                    .insert(id)
            });
        }

        let anchor_rect = anchor.rect(id, &ctx)?;

        let (pivot, anchor) = best_align.pivot_pos(&anchor_rect, gap);

        let mut area = Area::new(id)
            .order(kind.order())
            .pivot(pivot)
            .fixed_pos(anchor)
            .sense(sense)
            .interactable(interactable)
            .layout(layout)
            .sizing_pass(sizing_pass || !was_open_last_frame)
            .info(info.unwrap_or_else(|| {
                UiStackInfo::new(kind.into()).with_tag_value(
                    MenuConfig::MENU_CONFIG_TAG,
                    MenuConfig::new()
                        .close_behavior(close_behavior)
                        .style(style.clone()),
                )
            }));

        if let Some(width) = width {
            area = area.default_width(width);
        }
        if let Some(anchor_widget) = anchor_widget {
            area = area.accessibility_parent(anchor_widget);
        }
        if let Some(label) = accessibility_label {
            area = area.accessible_name(label);
        }

        let mut response = area.show(&ctx, |ui| {
            style.apply(ui.style_mut());
            let frame = frame.unwrap_or_else(|| Frame::popup(ui.style()));
            let inner = frame.show(ui, content).inner;
            if kind == PopupKind::Menu {
                MenuState::handle_keyboard(ui, anchor_widget);
            }
            inner
        });

        // Only a click whose press started while the popup was already open may close it.
        // Otherwise a popup opened on a pointer *press* (e.g. a right-press context menu)
        // would immediately close again on the following *release*.
        // This also covers the case where the popup was just opened with a click.
        let press_started_while_open_id = id.with("press_started_while_open");
        let (any_pressed, any_click) =
            ctx.input(|i| (i.pointer.any_pressed(), i.pointer.any_click()));
        let press_started_while_open = if just_opened {
            ctx.data_mut(|d| d.remove::<bool>(press_started_while_open_id));
            false
        } else if any_pressed {
            ctx.data_mut(|d| d.insert_temp(press_started_while_open_id, true));
            true
        } else {
            ctx.data(|d| d.get_temp(press_started_while_open_id))
                .unwrap_or(false)
        };
        let close_click = press_started_while_open && any_click;

        let closed_by_click = match close_behavior {
            PopupCloseBehavior::CloseOnClick => close_click,
            PopupCloseBehavior::CloseOnClickOutside => {
                close_click && response.response.clicked_elsewhere()
            }
            PopupCloseBehavior::IgnoreClicks => false,
        };

        // Mark the menu as shown, so the sub menu open state is not reset
        MenuState::mark_shown(&ctx, id);

        // If a submenu is open, the CloseBehavior is handled there
        let is_any_submenu_open = !MenuState::is_deepest_open_sub_menu(&response.response.ctx, id);

        let should_close = (!is_any_submenu_open && closed_by_click)
            || ctx.input(|i| i.key_pressed(Key::Escape))
            || response.response.should_close();

        if should_close {
            response.response.set_close();
            ctx.data_mut(|d| d.remove::<bool>(press_started_while_open_id));
        }

        match open_kind {
            OpenKind::Open | OpenKind::Closed => {}
            OpenKind::Bool(open) => {
                if should_close {
                    *open = false;
                }
            }
            OpenKind::Memory { .. } => {
                if should_close {
                    ctx.memory_mut(|mem| mem.close_popup(id));
                }
            }
        }

        Some(response)
    }
}

impl Popup<'_> {
    pub fn default_response_id(response: &Response) -> Id {
        response.id.with("popup")
    }

    pub fn is_id_open(ctx: &Context, popup_id: Id) -> bool {
        ctx.memory(|mem| mem.is_popup_open(popup_id))
    }

    pub fn is_any_open(ctx: &Context) -> bool {
        ctx.memory(|mem| mem.any_popup_open())
    }

    pub fn open_id(ctx: &Context, popup_id: Id) {
        ctx.memory_mut(|mem| mem.open_popup(popup_id));
    }

    pub fn toggle_id(ctx: &Context, popup_id: Id) {
        ctx.memory_mut(|mem| mem.toggle_popup(popup_id));
    }

    pub fn close_all(ctx: &Context) {
        ctx.memory_mut(|mem| mem.close_all_popups());
    }

    pub fn close_id(ctx: &Context, popup_id: Id) {
        ctx.memory_mut(|mem| mem.close_popup(popup_id));
    }

    pub fn position_of_id(ctx: &Context, popup_id: Id) -> Option<Pos2> {
        ctx.memory(|mem| mem.popup_position(popup_id))
    }
}
