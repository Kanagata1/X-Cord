use emath::{Align, NumExt as _};

use crate::{Layout, Ui, UiBuilder};

#[must_use = "You should call sides.show()"]
#[derive(Clone, Copy, Debug, Default)]
pub struct Sides {
    height: Option<f32>,
    spacing: Option<f32>,
    kind: SidesKind,
    wrap_mode: Option<crate::TextWrapMode>,
}

#[derive(Clone, Copy, Debug, Default)]
enum SidesKind {
    #[default]
    Extend,
    ShrinkLeft,
    ShrinkRight,
}

impl Sides {
    #[inline]
    pub fn new() -> Self {
        Default::default()
    }

    #[inline]
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    #[inline]
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = Some(spacing);
        self
    }

    #[inline]
    pub fn shrink_left(mut self) -> Self {
        self.kind = SidesKind::ShrinkLeft;
        self
    }

    #[inline]
    pub fn shrink_right(mut self) -> Self {
        self.kind = SidesKind::ShrinkRight;
        self
    }

    #[inline]
    pub fn extend(mut self) -> Self {
        self.kind = SidesKind::Extend;
        self
    }

    #[inline]
    pub fn wrap_mode(mut self, wrap_mode: crate::TextWrapMode) -> Self {
        self.wrap_mode = Some(wrap_mode);
        self
    }

    #[inline]
    pub fn truncate(mut self) -> Self {
        self.wrap_mode = Some(crate::TextWrapMode::Truncate);
        self
    }

    #[inline]
    pub fn wrap(mut self) -> Self {
        self.wrap_mode = Some(crate::TextWrapMode::Wrap);
        self
    }

    pub fn show<RetL, RetR>(
        self,
        ui: &mut Ui,
        add_left: impl FnOnce(&mut Ui) -> RetL,
        add_right: impl FnOnce(&mut Ui) -> RetR,
    ) -> (RetL, RetR) {
        let Self {
            height,
            spacing,
            mut kind,
            mut wrap_mode,
        } = self;
        let height = height.unwrap_or_else(|| ui.spacing().interact_size.y);
        let spacing = spacing.unwrap_or_else(|| ui.spacing().item_spacing.x);

        let mut top_rect = ui.available_rect_before_wrap();
        top_rect.max.y = top_rect.min.y + height;

        if ui.is_sizing_pass() {
            kind = SidesKind::Extend;
            wrap_mode = None;
        }

        match kind {
            SidesKind::ShrinkLeft => {
                let (right_rect, result_right) = Self::create_ui(
                    ui,
                    top_rect,
                    Layout::right_to_left(Align::Center),
                    add_right,
                    None,
                );
                let available_width = top_rect.width() - right_rect.width() - spacing;
                let left_rect_constraint =
                    top_rect.with_max_x(top_rect.min.x + available_width.at_least(0.0));
                let (left_rect, result_left) = Self::create_ui(
                    ui,
                    left_rect_constraint,
                    Layout::left_to_right(Align::Center),
                    add_left,
                    wrap_mode,
                );

                ui.advance_cursor_after_rect(left_rect | right_rect);
                (result_left, result_right)
            }
            SidesKind::ShrinkRight => {
                let (left_rect, result_left) = Self::create_ui(
                    ui,
                    top_rect,
                    Layout::left_to_right(Align::Center),
                    add_left,
                    None,
                );
                let right_rect_constraint = top_rect.with_min_x(left_rect.max.x + spacing);
                let (right_rect, result_right) = Self::create_ui(
                    ui,
                    right_rect_constraint,
                    Layout::right_to_left(Align::Center),
                    add_right,
                    wrap_mode,
                );

                ui.advance_cursor_after_rect(left_rect | right_rect);
                (result_left, result_right)
            }
            SidesKind::Extend => {
                let (left_rect, result_left) = Self::create_ui(
                    ui,
                    top_rect,
                    Layout::left_to_right(Align::Center),
                    add_left,
                    None,
                );
                let right_max_rect = top_rect.with_min_x(left_rect.max.x);
                let (right_rect, result_right) = Self::create_ui(
                    ui,
                    right_max_rect,
                    Layout::right_to_left(Align::Center),
                    add_right,
                    None,
                );

                let mut final_rect = left_rect | right_rect;
                let min_width = left_rect.width() + spacing + right_rect.width();

                if ui.is_sizing_pass() {
                    final_rect.max.x = left_rect.min.x + min_width;
                } else {
                    final_rect.max.x = final_rect.max.x.max(left_rect.min.x + min_width);
                }

                ui.advance_cursor_after_rect(final_rect);
                (result_left, result_right)
            }
        }
    }

    fn create_ui<Ret>(
        ui: &mut Ui,
        max_rect: emath::Rect,
        layout: Layout,
        add_content: impl FnOnce(&mut Ui) -> Ret,
        wrap_mode: Option<crate::TextWrapMode>,
    ) -> (emath::Rect, Ret) {
        let mut child_ui = ui.new_child(UiBuilder::new().max_rect(max_rect).layout(layout));
        if let Some(wrap_mode) = wrap_mode {
            child_ui.style_mut().wrap_mode = Some(wrap_mode);

            // Even truncated, a widget never gets narrower than e.g. its ellipsis,
            // so keep the shrinking side from painting over the other side.
            // Only the edge facing the other side is clipped.
            let mut clip_rect = child_ui.clip_rect();
            if layout.main_dir() == crate::Direction::RightToLeft {
                clip_rect.min.x = clip_rect.min.x.max(max_rect.min.x);
            } else {
                clip_rect.max.x = clip_rect.max.x.min(max_rect.max.x);
            }
            child_ui.set_clip_rect(clip_rect);
        }
        let result = add_content(&mut child_ui);
        (child_ui.min_rect(), result)
    }
}
