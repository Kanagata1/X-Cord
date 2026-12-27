use crate::{Color32, CornerRadius, MarginF32, Rect, RectShape, RoundedRect, Vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct Shadow {
    pub offset: [i8; 2],

    pub blur: u8,

    pub spread: u8,

    pub color: Color32,
}

#[test]
fn shadow_size() {
    assert_eq!(
        core::mem::size_of::<Shadow>(),
        8,
        "Shadow changed size! If it shrank - good! Update this test. If it grew - bad! Try to find a way to avoid it."
    );
}

impl Shadow {
    pub const NONE: Self = Self {
        offset: [0, 0],
        blur: 0,
        spread: 0,
        color: Color32::TRANSPARENT,
    };

    pub fn as_shape(&self, rect: Rect, corner_radius: impl Into<CornerRadius>) -> RectShape {
        // tessellator.clip_rect = clip_rect; // TODO(emilk): culling

        let Self {
            offset,
            blur,
            spread,
            color,
        } = *self;
        let [offset_x, offset_y] = offset;

        let (rect, corner_radius) = RoundedRect::new(
            rect.translate(Vec2::new(offset_x as _, offset_y as _)),
            corner_radius.into(),
        )
        .expand(f32::from(spread))
        .into_parts();

        RectShape::filled(rect, corner_radius, color).with_blur_width(blur as _)
    }

    pub fn margin(&self) -> MarginF32 {
        let Self {
            offset,
            blur,
            spread,
            color: _,
        } = *self;
        let spread = spread as f32;
        let blur = blur as f32;
        let [offset_x, offset_y] = offset;
        MarginF32 {
            left: spread + 0.5 * blur - offset_x as f32,
            right: spread + 0.5 * blur + offset_x as f32,
            top: spread + 0.5 * blur - offset_y as f32,
            bottom: spread + 0.5 * blur + offset_y as f32,
        }
    }
}
