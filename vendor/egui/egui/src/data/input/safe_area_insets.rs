use epaint::MarginF32;

use crate::emath::Rect;

#[derive(Debug, PartialEq, Copy, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct SafeAreaInsets(pub MarginF32);

impl core::ops::Sub<SafeAreaInsets> for Rect {
    type Output = Self;

    fn sub(self, rhs: SafeAreaInsets) -> Self::Output {
        self - rhs.0
    }
}
