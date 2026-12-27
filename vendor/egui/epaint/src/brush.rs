use crate::{Rect, TextureId};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct Brush {
    pub fill_texture_id: TextureId,

    pub uv: Rect,
}
