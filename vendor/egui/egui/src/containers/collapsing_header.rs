use crate::{
    AsIdSalt, Atom, AtomExt as _, Atoms, Context, Frame, Id, IdSalt, InnerResponse, IntoAtoms,
    Margin, NumExt as _, Rect, Response, Role, Sense, TextStyle, TextWrapMode, Ui, UiBuilder,
    UiKind, UiStackInfo, WidgetAtom, WidgetInfo, pos2, remap, remap_clamp, vec2,
};
use emath::GuiRounding as _;
use epaint::StrokeKind;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub(crate) struct InnerState {
    open: bool,

    #[cfg_attr(feature = "serde", serde(default))]
    open_height: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct CollapsingState {
    id: Id,
    state: InnerState,
}

impl CollapsingState {
    pub fn load(ctx: &Context, id: Id) -> Option<Self> {
        ctx.data_mut(|d| {
            d.get_persisted::<InnerState>(id)
                .map(|state| Self { id, state })
        })
    }

    pub fn store(&self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_persisted(self.id, self.state));
    }

    pub fn remove(&self, ctx: &Context) {
        ctx.data_mut(|d| d.remove::<InnerState>(self.id));
    }

    pub fn id(&self) -> Id {
        self.id
    }

    pub fn load_with_default_open(ctx: &Context, id: Id, default_open: bool) -> Self {
        Self::load(ctx, id).unwrap_or(Self {
            id,
            state: InnerState {
                open: default_open,
                open_height: None,
            },
        })
    }

    pub fn is_open(&self) -> bool {
        self.state.open
    }

    pub fn set_open(&mut self, open: bool) {
        self.state.open = open;
    }

    pub fn toggle(&mut self, ui: &Ui) {
        self.state.open = !self.state.open;
        ui.request_repaint();
    }

    pub fn openness(&self, ctx: &Context) -> f32 {
        if ctx.memory(|mem| mem.everything_is_visible()) {
            1.0
        } else {
            ctx.animate_bool_responsive(self.id, self.state.open)
        }
    }

    fn show_default_button_indented(&mut self, ui: &mut Ui) -> Response {
        self.show_button_indented(ui, paint_default_icon)
    }

    fn show_button_indented(
        &mut self,
        ui: &mut Ui,
        icon_fn: impl FnOnce(&mut Ui, f32, &Response) + 'static,
    ) -> Response {
        let size = vec2(ui.spacing().indent, ui.spacing().icon_width);
        let (_id, rect) = ui.allocate_space(size);
        let response = ui.interact(rect, self.id, Sense::click());
        if response.clicked() {
            self.toggle(ui);
        }

        let (mut icon_rect, _) = ui.spacing().icon_rectangles(response.rect);
        icon_rect.set_center(pos2(
            response.rect.left() + ui.spacing().indent / 2.0,
            response.rect.center().y,
        ));
        let openness = self.openness(ui.ctx());
        let small_icon_response = response.clone().with_new_rect(icon_rect);
        icon_fn(ui, openness, &small_icon_response);
        response
    }

    pub fn show_header<HeaderRet>(
        mut self,
        ui: &mut Ui,
        add_header: impl FnOnce(&mut Ui) -> HeaderRet,
    ) -> HeaderResponse<'_, HeaderRet> {
        let header_response = ui.horizontal(|ui| {
            let prev_item_spacing = ui.spacing_mut().item_spacing;
            ui.spacing_mut().item_spacing.x = 0.0; // the toggler button uses the full indent width
            let collapser = self.show_default_button_indented(ui);
            ui.spacing_mut().item_spacing = prev_item_spacing;
            (collapser, add_header(ui))
        });
        HeaderResponse {
            state: self,
            ui,
            toggle_button_response: header_response.inner.0,
            header_response: InnerResponse {
                response: header_response.response,
                inner: header_response.inner.1,
            },
        }
    }

    pub fn show_body_indented<R>(
        &mut self,
        header_response: &Response,
        ui: &mut Ui,
        add_body: impl FnOnce(&mut Ui) -> R,
    ) -> Option<InnerResponse<R>> {
        let id = self.id;
        self.show_body_unindented(ui, |ui| {
            ui.indent(id, |ui| {
                // make as wide as the header:
                ui.expand_to_include_x(header_response.rect.right());
                add_body(ui)
            })
            .inner
        })
    }

    pub fn show_body_unindented<R>(
        &mut self,
        ui: &mut Ui,
        add_body: impl FnOnce(&mut Ui) -> R,
    ) -> Option<InnerResponse<R>> {
        let openness = self.openness(ui.ctx());

        let builder = UiBuilder::new()
            .ui_stack_info(UiStackInfo::new(UiKind::Collapsible))
            .closable();

        if openness <= 0.0 {
            self.store(ui.ctx()); // we store any earlier toggling as promised in the docstring
            None
        } else if openness < 1.0 {
            // The spacing between the header and the body. We animate this too.
            let item_spacing = ui.spacing().item_spacing.y;

            let fallback_height_guess = 10.0; // Just use a placeholder value that shows some movement for the first frame
            let full_height = self.state.open_height.unwrap_or(fallback_height_guess);

            let clipped_child_height =
                (remap_clamp(openness, 0.0..=1.0, 0.0..=full_height + item_spacing) - item_spacing)
                    .round_ui();

            if clipped_child_height < 0.0 {
                ui.add_space(clipped_child_height); // animate the spacing!
            }

            Some(ui.scope_builder(builder, |child_ui| {
                let clipped_child_height = clipped_child_height.at_least(0.0);

                {
                    let mut clip_rect = child_ui.clip_rect();
                    clip_rect.max.y = f32::min(
                        clip_rect.max.y,
                        child_ui.max_rect().top() + clipped_child_height,
                    );
                    child_ui.set_clip_rect(clip_rect);
                }

                let ret = add_body(child_ui);

                let mut min_rect = child_ui.min_rect();
                self.state.open_height = Some(min_rect.height());
                if child_ui.should_close() {
                    self.state.open = false;
                }
                self.store(child_ui.ctx()); // remember the height

                // Pretend children took up at most `clipped_child_height` space:
                min_rect.max.y = f32::min(min_rect.max.y, min_rect.top() + clipped_child_height);
                child_ui.force_set_min_rect(min_rect);
                ret
            }))
        } else {
            let ret_response = ui.scope_builder(builder, add_body);
            if ret_response.response.should_close() {
                self.state.open = false;
            }
            let full_size = ret_response.response.rect.size();
            self.state.open_height = Some(full_size.y);
            self.store(ui.ctx()); // remember the height
            Some(ret_response)
        }
    }

    pub fn show_toggle_button(
        &mut self,
        ui: &mut Ui,
        icon_fn: impl FnOnce(&mut Ui, f32, &Response) + 'static,
    ) -> Response {
        self.show_button_indented(ui, icon_fn)
    }
}

#[must_use = "Remember to show the body"]
pub struct HeaderResponse<'ui, HeaderRet> {
    state: CollapsingState,
    ui: &'ui mut Ui,
    toggle_button_response: Response,
    header_response: InnerResponse<HeaderRet>,
}

impl<HeaderRet> HeaderResponse<'_, HeaderRet> {
    pub fn is_open(&self) -> bool {
        self.state.is_open()
    }

    pub fn set_open(&mut self, open: bool) {
        self.state.set_open(open);
    }

    pub fn toggle(&mut self) {
        self.state.toggle(self.ui);
    }

    pub fn body<BodyRet>(
        mut self,
        add_body: impl FnOnce(&mut Ui) -> BodyRet,
    ) -> (
        Response,
        InnerResponse<HeaderRet>,
        Option<InnerResponse<BodyRet>>,
    ) {
        let body_response =
            self.state
                .show_body_indented(&self.header_response.response, self.ui, add_body);
        (
            self.toggle_button_response,
            self.header_response,
            body_response,
        )
    }

    pub fn body_unindented<BodyRet>(
        mut self,
        add_body: impl FnOnce(&mut Ui) -> BodyRet,
    ) -> (
        Response,
        InnerResponse<HeaderRet>,
        Option<InnerResponse<BodyRet>>,
    ) {
        let body_response = self.state.show_body_unindented(self.ui, add_body);
        (
            self.toggle_button_response,
            self.header_response,
            body_response,
        )
    }
}

// ----------------------------------------------------------------------------

pub fn paint_default_icon(ui: &mut Ui, openness: f32, response: &Response) {
    let visuals = ui.style().interact(response);

    let rect = response.rect;

    // Draw a pointy triangle arrow:
    let rect = Rect::from_center_size(rect.center(), vec2(rect.width(), rect.height()) * 0.75);
    let rect = rect.expand(visuals.expansion);
    use core::f32::consts::TAU;
    let rotation = remap(openness, 0.0..=1.0, -TAU * 0.25..=0.0);

    ui.painter().add(epaint::Shape::rotated_triangle(
        rect,
        rotation,
        visuals.fg_stroke.color,
    ));
}

pub type IconPainter = Box<dyn FnOnce(&mut Ui, f32, &Response)>;

#[must_use = "You should call .show()"]
pub struct CollapsingHeader<'a> {
    atoms: Atoms<'a>,
    default_open: bool,
    open: Option<bool>,
    id_salt: IdSalt,
    enabled: bool,
    selectable: bool,
    selected: bool,
    show_background: bool,
    icon: Option<IconPainter>,
    wrap_mode: Option<TextWrapMode>,
}

impl<'a> CollapsingHeader<'a> {
    pub fn new(atoms: impl IntoAtoms<'a>) -> Self {
        let atoms = atoms.into_atoms();
        let id_salt = atoms.salt();
        Self {
            atoms,
            default_open: false,
            open: None,
            id_salt,
            enabled: true,
            selectable: false,
            selected: false,
            show_background: false,
            icon: None,
            wrap_mode: None,
        }
    }

    pub fn custom(
        ui: &mut Ui,
        id_salt: impl AsIdSalt,
        ui_header: impl FnOnce(&mut Ui),
        ui_body: impl FnOnce(&mut Ui),
    ) {
        let id = ui.make_persistent_id(id_salt);
        CollapsingState::load_with_default_open(ui.ctx(), id, false)
            .show_header(ui, ui_header)
            .body(ui_body);
    }

    #[inline]
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    #[inline]
    pub fn open(mut self, open: Option<bool>) -> Self {
        self.open = open;
        self
    }

    #[inline]
    pub fn id_salt(mut self, id_salt: impl AsIdSalt) -> Self {
        self.id_salt = IdSalt::new(id_salt);
        self
    }

    #[inline]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    #[inline]
    pub fn show_background(mut self, show_background: bool) -> Self {
        self.show_background = show_background;
        self
    }

    #[inline]
    pub fn wrap_mode(mut self, wrap_mode: TextWrapMode) -> Self {
        self.wrap_mode = Some(wrap_mode);
        self
    }

    #[inline]
    pub fn icon(mut self, icon_fn: impl FnOnce(&mut Ui, f32, &Response) + 'static) -> Self {
        self.icon = Some(Box::new(icon_fn));
        self
    }
}

struct Prepared {
    header_response: Response,
    state: CollapsingState,
    openness: f32,
}

impl CollapsingHeader<'_> {
    fn begin(self, ui: &mut Ui) -> Prepared {
        assert!(
            ui.layout().main_dir().is_vertical(),
            "Horizontal collapsing is unimplemented"
        );
        let Self {
            icon,
            mut atoms,
            default_open,
            open,
            id_salt,
            enabled: _,
            selectable,
            selected,
            show_background,
            wrap_mode,
        } = self;

        let id = ui.make_persistent_id(id_salt);
        let text = atoms.text().map(String::from);

        let spacing = ui.spacing();
        let gap = spacing.icon_spacing;
        let mut margin = Margin::from(spacing.button_padding);
        margin.left = 0;
        let mut min_size = spacing.interact_size;
        if ui.visuals().collapsing_header_frame {
            min_size.x = min_size.x.max(ui.available_rect_before_wrap().width()); // fill full width
        }

        // Reserve room for the icon, so the text starts at `indent`:
        atoms.push_left(Atom::default().atom_size(vec2((spacing.indent - gap).at_least(0.0), 0.0)));

        let prepared = WidgetAtom::new(atoms)
            .id(id)
            .sense(Sense::click())
            .fallback_font(TextStyle::Button)
            .wrap_mode(wrap_mode.unwrap_or(TextWrapMode::Extend))
            .align2(emath::Align2::LEFT_CENTER)
            .gap(gap)
            .frame(Frame::NONE.inner_margin(margin))
            .min_size(min_size)
            .allocate(ui);

        let mut header_response = prepared.response.clone();
        let rect = header_response.rect;

        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, default_open);
        if let Some(open) = open {
            if open != state.is_open() {
                state.toggle(ui);
                header_response.mark_changed();
            }
        } else if header_response.clicked() {
            state.toggle(ui);
            header_response.mark_changed();
        }

        header_response.widget_info(|| match &text {
            Some(text) => WidgetInfo::labeled(Role::DisclosureTriangle, ui.is_enabled(), text),
            None => WidgetInfo::new(Role::DisclosureTriangle),
        });

        ui.ctx().accesskit_node_builder(header_response.id, |node| {
            node.set_expanded(state.is_open());
        });

        let openness = state.openness(ui.ctx());

        if ui.is_rect_visible(rect) {
            let visuals = ui.style().interact_selectable(&header_response, selected);

            if ui.visuals().collapsing_header_frame || show_background {
                ui.painter().add(epaint::RectShape::new(
                    header_response.rect.expand(visuals.expansion),
                    visuals.corner_radius,
                    visuals.weak_bg_fill,
                    visuals.bg_stroke,
                    StrokeKind::Inside,
                ));
            }

            if selected || selectable && (header_response.hovered() || header_response.has_focus())
            {
                let rect = rect.expand(visuals.expansion);

                ui.painter().rect(
                    rect,
                    visuals.corner_radius,
                    visuals.bg_fill,
                    visuals.bg_stroke,
                    StrokeKind::Inside,
                );
            }

            {
                let (mut icon_rect, _) = ui.spacing().icon_rectangles(header_response.rect);
                icon_rect.set_center(pos2(
                    header_response.rect.left() + ui.spacing().indent / 2.0,
                    header_response.rect.center().y,
                ));
                let icon_response = header_response.clone().with_new_rect(icon_rect);
                if let Some(icon) = icon {
                    icon(ui, openness, &icon_response);
                } else {
                    paint_default_icon(ui, openness, &icon_response);
                }
            }

            let mut prepared = prepared;
            prepared.container.fallback_text_color = visuals.text_color();
            prepared.paint(ui);
        }

        Prepared {
            header_response,
            state,
            openness,
        }
    }

    #[inline]
    pub fn show<R>(
        self,
        ui: &mut Ui,
        add_body: impl FnOnce(&mut Ui) -> R,
    ) -> CollapsingResponse<R> {
        self.show_dyn(ui, Box::new(add_body), true)
    }

    #[inline]
    pub fn show_unindented<R>(
        self,
        ui: &mut Ui,
        add_body: impl FnOnce(&mut Ui) -> R,
    ) -> CollapsingResponse<R> {
        self.show_dyn(ui, Box::new(add_body), false)
    }

    fn show_dyn<'c, R>(
        self,
        ui: &mut Ui,
        add_body: Box<dyn FnOnce(&mut Ui) -> R + 'c>,
        indented: bool,
    ) -> CollapsingResponse<R> {
        // Make sure body is bellow header,
        // and make sure it is one unit (necessary for putting a [`CollapsingHeader`] in a grid).
        ui.vertical(|ui| {
            if !self.enabled {
                ui.disable();
            }

            let Prepared {
                header_response,
                mut state,
                openness,
            } = self.begin(ui); // show the header

            let ret_response = if indented {
                state.show_body_indented(&header_response, ui, add_body)
            } else {
                state.show_body_unindented(ui, add_body)
            };

            if let Some(ret_response) = ret_response {
                CollapsingResponse {
                    header_response,
                    body_response: Some(ret_response.response),
                    body_returned: Some(ret_response.inner),
                    openness,
                }
            } else {
                CollapsingResponse {
                    header_response,
                    body_response: None,
                    body_returned: None,
                    openness,
                }
            }
        })
        .inner
    }
}

pub struct CollapsingResponse<R> {
    pub header_response: Response,

    pub body_response: Option<Response>,

    pub body_returned: Option<R>,

    pub openness: f32,
}

impl<R> CollapsingResponse<R> {
    pub fn fully_closed(&self) -> bool {
        self.openness <= 0.0
    }

    pub fn fully_open(&self) -> bool {
        self.openness >= 1.0
    }
}
