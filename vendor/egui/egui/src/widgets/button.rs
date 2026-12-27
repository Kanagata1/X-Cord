use crate::{
    Atom, AtomExt as _, AtomKind, Atoms, Color32, CornerRadius, Image, IntoAtoms, NumExt as _,
    Response, Role, Sense, Stroke, TextStyle, TextWrapMode, Ui, Vec2, Widget, WidgetAtom,
    WidgetAtomResponse, WidgetInfo, WidgetText,
    class::{ClassName, Classes, HasClasses},
    widget_style::ButtonStyle,
};

#[must_use = "You should put this widget in a ui with `ui.add(widget);`"]
pub struct Button<'a> {
    layout: WidgetAtom<'a>,
    fill: Option<Color32>,
    stroke: Option<Stroke>,
    min_size: Vec2,
    corner_radius: Option<CornerRadius>,
    selected: Option<bool>,
    limit_image_size: bool,
    classes: Classes,
}

impl<'a> Button<'a> {
    pub const CLASS_SELECTED: ClassName = ClassName::from_static("egui::selected");

    pub const CLASS_SMALL: ClassName = ClassName::from_static("egui::small");

    pub const CLASS_NO_FRAME: ClassName = ClassName::from_static("egui::no_frame");

    pub const CLASS_FRAME: ClassName = ClassName::from_static("egui::frame");

    pub const CLASS_HIDE_FRAME_WHEN_INACTIVE: ClassName =
        ClassName::from_static("egui::button::hide_frame_when_inactive");

    pub const CLASS_IMAGE_TINT_FOLLOWS_TEXT_COLOR: ClassName =
        ClassName::from_static("egui::button::image_tint_follows_text_color");

    pub fn new(atoms: impl IntoAtoms<'a>) -> Self {
        Self {
            layout: WidgetAtom::new(atoms.into_atoms())
                .sense(Sense::click())
                .fallback_font(TextStyle::Button),
            fill: None,
            stroke: None,
            min_size: Vec2::ZERO,
            corner_radius: None,
            selected: None,
            limit_image_size: false,
            classes: Classes::default(),
        }
    }

    pub fn selectable(selected: bool, atoms: impl IntoAtoms<'a>) -> Self {
        Self::new(atoms)
            .selected(selected)
            .frame_when_inactive(selected)
            .frame(true)
    }

    pub fn image(image: impl Into<Image<'a>>) -> Self {
        Self::opt_image_and_text(Some(image.into()), None)
    }

    pub fn image_and_text(image: impl Into<Image<'a>>, text: impl Into<WidgetText>) -> Self {
        Self::opt_image_and_text(Some(image.into()), Some(text.into()))
    }

    pub fn opt_image_and_text(image: Option<Image<'a>>, text: Option<WidgetText>) -> Self {
        let mut button = Self::new(());
        if let Some(image) = image {
            button.layout.push_right(image);
        }
        if let Some(text) = text {
            button.layout.push_right(text);
        }
        button.limit_image_size = true;
        button
    }

    #[inline]
    pub fn wrap_mode(mut self, wrap_mode: TextWrapMode) -> Self {
        self.layout = self.layout.wrap_mode(wrap_mode);
        self
    }

    #[inline]
    pub fn wrap(self) -> Self {
        self.wrap_mode(TextWrapMode::Wrap)
    }

    #[inline]
    pub fn truncate(self) -> Self {
        self.wrap_mode(TextWrapMode::Truncate)
    }

    #[inline]
    pub fn fill(mut self, fill: impl Into<Color32>) -> Self {
        self.fill = Some(fill.into());
        self.frame(true)
    }

    #[inline]
    pub fn stroke(mut self, stroke: impl Into<Stroke>) -> Self {
        self.stroke = Some(stroke.into());
        self.frame(true)
    }

    #[inline]
    pub fn small(self) -> Self {
        self.with_class(Self::CLASS_SMALL)
    }

    #[inline]
    pub fn frame(mut self, frame: bool) -> Self {
        self.set_class(Self::CLASS_FRAME, frame);
        self.set_class(Self::CLASS_NO_FRAME, !frame);
        self
    }

    #[inline]
    pub fn frame_when_inactive(mut self, frame_when_inactive: bool) -> Self {
        self.set_class(Self::CLASS_HIDE_FRAME_WHEN_INACTIVE, !frame_when_inactive);
        self
    }

    #[inline]
    pub fn sense(mut self, sense: Sense) -> Self {
        self.layout = self.layout.sense(sense);
        self
    }

    #[inline]
    pub fn min_size(mut self, min_size: Vec2) -> Self {
        self.min_size = min_size;
        self
    }

    #[inline]
    pub fn corner_radius(mut self, corner_radius: impl Into<CornerRadius>) -> Self {
        self.corner_radius = Some(corner_radius.into());
        self
    }

    #[inline]
    pub fn image_tint_follows_text_color(mut self, image_tint_follows_text_color: bool) -> Self {
        self.set_class(
            Self::CLASS_IMAGE_TINT_FOLLOWS_TEXT_COLOR,
            image_tint_follows_text_color,
        );
        self
    }

    #[inline]
    pub fn shortcut_text(mut self, shortcut_text: impl IntoAtoms<'a>) -> Self {
        self.layout.push_right(Atom::grow());

        for mut atom in shortcut_text.into_atoms() {
            atom.kind = match atom.kind {
                AtomKind::Text(text) => AtomKind::Text(text.weak()),
                other => other,
            };
            self.layout.push_right(atom);
        }

        self
    }

    #[inline]
    pub fn left_text(mut self, left_text: impl IntoAtoms<'a>) -> Self {
        self.layout.push_left(Atom::grow());

        for atom in left_text.into_atoms() {
            self.layout.push_left(atom);
        }

        self
    }

    #[inline]
    pub fn right_text(mut self, right_text: impl IntoAtoms<'a>) -> Self {
        self.layout.push_right(Atom::grow());

        for atom in right_text.into_atoms() {
            self.layout.push_right(atom);
        }

        self
    }

    #[inline]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self.set_class(Self::CLASS_SELECTED, selected);
        self
    }

    #[inline]
    pub fn gap(mut self, gap: f32) -> Self {
        self.layout = self.layout.gap(gap);
        self
    }

    pub fn atoms(&self) -> &Atoms<'a> {
        &self.layout.atoms
    }

    pub fn atom_ui(self, ui: &mut Ui) -> WidgetAtomResponse {
        let Button {
            mut layout,
            fill,
            stroke,
            min_size,
            corner_radius,
            selected,
            limit_image_size,
            classes,
        } = self;

        if limit_image_size {
            layout.map_atoms(|atom| {
                if matches!(&atom.kind, AtomKind::Image(_)) {
                    atom.atom_max_height_font_size(ui)
                } else {
                    atom
                }
            });
        }

        let text = layout.text().map(String::from);

        let id = ui.next_auto_id();
        let ButtonStyle {
            atom_layout: mut atom_layout_style,
        } = ui.widget_style(id, &classes);

        let min_size = min_size.at_least(atom_layout_style.min_size);

        // Override global style by local style
        if let Some(stroke) = stroke {
            atom_layout_style.frame = atom_layout_style.frame.stroke(stroke);
        }
        if let Some(fill) = fill {
            atom_layout_style.frame = atom_layout_style.frame.fill(fill);
        }
        if let Some(corner_radius) = corner_radius {
            atom_layout_style.frame = atom_layout_style.frame.corner_radius(corner_radius);
        }

        let prepared = atom_layout_style
            .apply(layout)
            .min_size(min_size)
            .allocate(ui);

        // Get WidgetAtomResponse, empty if not visible
        let response = if ui.is_rect_visible(prepared.response.rect) {
            prepared.paint(ui)
        } else {
            WidgetAtomResponse::empty(prepared.response)
        };

        if let Some(cursor) = ui.visuals().interact_cursor
            && response.response.hovered()
        {
            ui.ctx().set_cursor_icon(cursor);
        }

        response.response.widget_info(|| match (selected, &text) {
            (Some(selected), Some(text)) => {
                WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, text)
            }
            (Some(selected), None) => {
                let mut info = WidgetInfo::new(Role::Button);
                info.enabled = ui.is_enabled();
                info.selected = Some(selected);
                info
            }
            (None, Some(text)) => WidgetInfo::labeled(Role::Button, ui.is_enabled(), text),
            (None, None) => WidgetInfo::new(Role::Button),
        });

        response
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.atom_ui(ui).response
    }
}

impl HasClasses for Button<'_> {
    fn classes(&self) -> &Classes {
        &self.classes
    }

    fn classes_mut(&mut self) -> &mut Classes {
        &mut self.classes
    }
}
