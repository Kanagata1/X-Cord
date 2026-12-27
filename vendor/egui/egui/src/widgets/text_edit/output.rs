use alloc::sync::Arc;

use crate::text::CCursorRange;

pub struct TextEditOutput {
    pub response: crate::WidgetAtomResponse,

    pub galley: Arc<crate::Galley>,

    pub galley_pos: crate::Pos2,

    pub text_clip_rect: crate::Rect,

    pub state: super::TextEditState,

    pub cursor_range: Option<CCursorRange>,
}

// TODO(emilk): add `output.paint` and `output.store` and split out that code from `TextEdit::show`.
