#![cfg_attr(feature = "document-features", doc = document_features::document_features!())]

#![expect(clippy::float_cmp)]
#![expect(clippy::manual_range_contains)]
#![warn(clippy::std_instead_of_alloc)]

extern crate alloc;

mod brush;
pub mod color;
mod corner_radius;
mod corner_radius_f32;
mod direction;
pub mod image;
mod margin;
mod margin_f32;
mod mesh;
pub mod mutex;
mod rounded_rect;
mod shadow;
pub mod shape_transform;
mod shapes;
pub mod stats;
mod stroke;
pub mod tessellator;
pub mod text;
mod texture_atlas;
mod texture_handle;
pub mod textures;
pub mod util;
mod viewport;

pub use self::{
    brush::Brush,
    color::ColorMode,
    corner_radius::CornerRadius,
    corner_radius_f32::CornerRadiusF32,
    direction::Direction,
    image::{ColorImage, FontColorTransferFunction, ImageData, ImageDelta},
    margin::Margin,
    margin_f32::*,
    mesh::{Mesh, Mesh16, Vertex},
    rounded_rect::RoundedRect,
    shadow::Shadow,
    shapes::{
        BandPoint, BandShape, CircleShape, CubicBezierShape, EllipseShape, PaintCallback,
        PaintCallbackInfo, PathShape, QuadraticBezierShape, RectShape, Shape, TextShape,
    },
    stats::PaintStats,
    stroke::{PathStroke, Stroke, StrokeKind},
    tessellator::{TessellationOptions, Tessellator},
    text::{FontFamily, FontId, Fonts, FontsView, Galley, TextOptions},
    texture_atlas::{PreparedDisc, TextureAtlas},
    texture_handle::TextureHandle,
    textures::TextureManager,
    viewport::ViewportInPixels,
};

pub use ecolor::{Color32, Hsva, HsvaGamma, Rgba};
pub use emath::{Pos2, Rect, Vec2, pos2, vec2};

pub use ecolor;
pub use emath;

#[cfg(feature = "default_fonts")]
pub use epaint_default_fonts::special_emojis;

#[cfg(feature = "color-hex")]
pub use ecolor::hex_color;

pub const WHITE_UV: emath::Pos2 = emath::pos2(0.0, 0.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum TextureId {
    Managed(u64),

    User(u64),
}

impl Default for TextureId {
    fn default() -> Self {
        Self::Managed(0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClippedShape {
    pub clip_rect: emath::Rect,

    pub shape: Shape,

    pub transform_after_tessellation: emath::TSTransform,
}

impl ClippedShape {
    #[inline]
    pub fn new(clip_rect: emath::Rect, shape: impl Into<Shape>) -> Self {
        Self {
            clip_rect,
            shape: shape.into(),
            transform_after_tessellation: emath::TSTransform::IDENTITY,
        }
    }

    pub fn transform(&mut self, transform: emath::TSTransform) {
        self.clip_rect = transform * self.clip_rect;
        if self.transform_after_tessellation == emath::TSTransform::IDENTITY {
            self.shape.transform(transform);
        } else {
            // The shape is tessellated in its own coordinate space, so the new transform has to
            // apply to the finished rendering too, or the two would fight over the pixel grid.
            self.transform_after_tessellation = transform * self.transform_after_tessellation;
        }
    }
}

#[derive(Clone, Debug)]
pub struct ClippedPrimitive {
    pub clip_rect: emath::Rect,

    pub primitive: Primitive,
}

#[derive(Clone, Debug)]
pub enum Primitive {
    Mesh(Mesh),
    Callback(PaintCallback),

    Clear(emath::Rect),
}

// ---------------------------------------------------------------------------

pub const HAS_RAYON: bool = cfg!(feature = "rayon");
