use ecolor::linear_f32_from_linear_u8;
use emath::Vec2;

use crate::{Color32, textures::TextureOptions};
use alloc::sync::Arc;

#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum ImageData {
    Color(Arc<ColorImage>),
}

impl ImageData {
    #[inline]
    pub fn resolution(&self) -> [usize; 2] {
        match self {
            Self::Color(image) => image.resolution,
        }
    }

    #[deprecated = "Renamed 'resolution'"]
    pub fn size(&self) -> [usize; 2] {
        self.resolution()
    }

    pub fn width(&self) -> usize {
        self.resolution()[0]
    }

    pub fn height(&self) -> usize {
        self.resolution()[1]
    }

    pub fn bytes_per_pixel(&self) -> usize {
        match self {
            Self::Color(_) => 4,
        }
    }
}

// ----------------------------------------------------------------------------

#[derive(Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct ColorImage {
    resolution: [usize; 2],

    source_size: Vec2,

    pixels: Vec<Color32>,
}

impl ColorImage {
    pub fn new(resolution: [usize; 2], pixels: Vec<Color32>) -> Self {
        assert!(
            resolution[0] * resolution[1] == pixels.len(),
            "resolution: {resolution:?}, pixels.len(): {}",
            pixels.len()
        );
        Self {
            resolution,
            source_size: Vec2::new(resolution[0] as f32, resolution[1] as f32),
            pixels,
        }
    }

    pub fn filled(resolution: [usize; 2], color: Color32) -> Self {
        Self::new(resolution, vec![color; resolution[0] * resolution[1]])
    }

    pub fn from_rgba_unmultiplied(resolution: [usize; 2], rgba: &[u8]) -> Self {
        assert_eq!(
            resolution[0] * resolution[1] * 4,
            rgba.len(),
            "resolution: {:?}, rgba.len(): {}",
            resolution,
            rgba.len()
        );
        let pixels = rgba
            .chunks_exact(4)
            .map(|p| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3]))
            .collect();
        Self::new(resolution, pixels)
    }

    pub fn from_rgba_premultiplied(resolution: [usize; 2], rgba: &[u8]) -> Self {
        assert_eq!(
            resolution[0] * resolution[1] * 4,
            rgba.len(),
            "resolution: {:?}, rgba.len(): {}",
            resolution,
            rgba.len()
        );
        let pixels = rgba
            .chunks_exact(4)
            .map(|p| Color32::from_rgba_premultiplied(p[0], p[1], p[2], p[3]))
            .collect();
        Self::new(resolution, pixels)
    }

    pub fn from_gray(resolution: [usize; 2], gray: &[u8]) -> Self {
        assert_eq!(
            resolution[0] * resolution[1],
            gray.len(),
            "resolution: {:?}, gray.len(): {}",
            resolution,
            gray.len()
        );
        let pixels = gray.iter().map(|p| Color32::from_gray(*p)).collect();
        Self::new(resolution, pixels)
    }

    #[doc(alias = "from_grey_iter")]
    pub fn from_gray_iter(resolution: [usize; 2], gray_iter: impl Iterator<Item = u8>) -> Self {
        let pixels: Vec<_> = gray_iter.map(Color32::from_gray).collect();
        assert_eq!(
            resolution[0] * resolution[1],
            pixels.len(),
            "resolution: {:?}, pixels.len(): {}",
            resolution,
            pixels.len()
        );
        Self::new(resolution, pixels)
    }

    #[cfg(feature = "bytemuck")]
    pub fn as_raw(&self) -> &[u8] {
        bytemuck::cast_slice(&self.pixels)
    }

    #[cfg(feature = "bytemuck")]
    pub fn as_raw_mut(&mut self) -> &mut [u8] {
        bytemuck::cast_slice_mut(&mut self.pixels)
    }

    pub fn from_rgb(resolution: [usize; 2], rgb: &[u8]) -> Self {
        assert_eq!(
            resolution[0] * resolution[1] * 3,
            rgb.len(),
            "resolution: {:?}, rgb.len(): {}",
            resolution,
            rgb.len()
        );
        let pixels = rgb
            .chunks_exact(3)
            .map(|p| Color32::from_rgb(p[0], p[1], p[2]))
            .collect();
        Self::new(resolution, pixels)
    }

    pub fn example() -> Self {
        let width = 128;
        let height = 64;
        let mut img = Self::filled([width, height], Color32::TRANSPARENT);
        for y in 0..height {
            for x in 0..width {
                let h = x as f32 / width as f32;
                let s = 1.0;
                let v = 1.0;
                let a = y as f32 / height as f32;
                img[(x, y)] = crate::Hsva { h, s, v, a }.into();
            }
        }
        img
    }

    #[inline]
    pub fn with_source_size(mut self, source_size: Vec2) -> Self {
        self.source_size = source_size;
        self
    }

    #[inline]
    pub fn resolution(&self) -> [usize; 2] {
        self.resolution
    }

    #[deprecated = "Renamed 'resolution'"]
    pub fn size(&self) -> [usize; 2] {
        self.resolution()
    }

    #[inline]
    pub fn width(&self) -> usize {
        self.resolution[0]
    }

    #[inline]
    pub fn height(&self) -> usize {
        self.resolution[1]
    }

    #[inline]
    pub fn pixels(&self) -> &[Color32] {
        &self.pixels
    }

    #[inline]
    pub fn pixels_mut(&mut self) -> &mut [Color32] {
        &mut self.pixels
    }

    #[inline]
    pub fn source_size(&self) -> Vec2 {
        self.source_size
    }

    pub(crate) fn grow_to_min_height(&mut self, required_height: usize) -> bool {
        while required_height >= self.height() {
            self.resolution[1] *= 2;
        }

        let num_pixels = self.width() * self.height();
        if self.pixels.len() < num_pixels {
            self.pixels.resize(num_pixels, Color32::TRANSPARENT);
            true
        } else {
            false
        }
    }

    pub fn region(&self, region: &emath::Rect, pixels_per_point: Option<f32>) -> Self {
        let pixels_per_point = pixels_per_point.unwrap_or(1.0);
        let min_x = (region.min.x * pixels_per_point) as usize;
        let max_x = (region.max.x * pixels_per_point) as usize;
        let min_y = (region.min.y * pixels_per_point) as usize;
        let max_y = (region.max.y * pixels_per_point) as usize;
        assert!(
            min_x <= max_x && min_y <= max_y,
            "Screenshot region is invalid: {region:?}"
        );
        let width = max_x - min_x;
        let height = max_y - min_y;
        let mut output = Vec::with_capacity(width * height);
        let row_stride = self.resolution[0];

        for row in min_y..max_y {
            output.extend_from_slice(
                &self.pixels[row * row_stride + min_x..row * row_stride + max_x],
            );
        }
        Self::new([width, height], output)
    }

    pub fn region_by_pixels(&self, [x, y]: [usize; 2], [w, h]: [usize; 2]) -> Self {
        assert!(
            x + w <= self.width(),
            "x + w should be <= self.width(), but x: {}, w: {}, width: {}",
            x,
            w,
            self.width()
        );
        assert!(
            y + h <= self.height(),
            "y + h should be <= self.height(), but y: {}, h: {}, height: {}",
            y,
            h,
            self.height()
        );

        let mut pixels = Vec::with_capacity(w * h);
        for y in y..y + h {
            let offset = y * self.width() + x;
            pixels.extend(&self.pixels[offset..(offset + w)]);
        }
        assert_eq!(
            pixels.len(),
            w * h,
            "pixels.len should be w * h, but got {}",
            pixels.len()
        );
        Self::new([w, h], pixels)
    }
}

impl core::ops::Index<(usize, usize)> for ColorImage {
    type Output = Color32;

    #[inline]
    fn index(&self, (x, y): (usize, usize)) -> &Color32 {
        let [w, h] = self.resolution;
        assert!(x < w && y < h, "x: {x}, y: {y}, w: {w}, h: {h}");
        &self.pixels[y * w + x]
    }
}

impl core::ops::IndexMut<(usize, usize)> for ColorImage {
    #[inline]
    fn index_mut(&mut self, (x, y): (usize, usize)) -> &mut Color32 {
        let [w, h] = self.resolution;
        assert!(x < w && y < h, "x: {x}, y: {y}, w: {w}, h: {h}");
        &mut self.pixels[y * w + x]
    }
}

impl From<ColorImage> for ImageData {
    #[inline(always)]
    fn from(image: ColorImage) -> Self {
        Self::Color(Arc::new(image))
    }
}

impl From<Arc<ColorImage>> for ImageData {
    #[inline]
    fn from(image: Arc<ColorImage>) -> Self {
        Self::Color(image)
    }
}

impl core::fmt::Debug for ColorImage {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ColorImage")
            .field("resolution", &self.resolution)
            .field("pixel-count", &self.pixels.len())
            .finish_non_exhaustive()
    }
}

// ----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum FontColorTransferFunction {
    Off,

    Gamma(f32),

    #[default]
    TwoCoverageMinusCoverageSq,
}

impl FontColorTransferFunction {
    pub const LIGHT_MODE_DEFAULT: Self = Self::Off;

    pub const DARK_MODE_DEFAULT: Self = Self::TwoCoverageMinusCoverageSq;

    #[inline(always)]
    pub fn to_atlas_color(self, input_color: Color32) -> Color32 {
        match self {
            Self::Off | Self::Gamma(1.0) => input_color,

            Self::Gamma(gamma) => {
                let coverage = linear_f32_from_linear_u8(input_color.a());
                let alpha = coverage.powf(gamma);
                Color32::from_white_alpha(ecolor::linear_u8_from_linear_f32(alpha))
            }

            Self::TwoCoverageMinusCoverageSq => {
                let coverage = linear_f32_from_linear_u8(input_color.a());
                let alpha = 2.0 * coverage - coverage * coverage;
                Color32::from_white_alpha(ecolor::linear_u8_from_linear_f32(alpha))
            }
        }
    }

    #[inline(always)]
    pub fn alpha_from_coverage(self, coverage: f32) -> f32 {
        let coverage = coverage.clamp(0.0, 1.0);
        match self {
            Self::Off | Self::Gamma(1.0) => coverage,
            Self::Gamma(gamma) => coverage.powf(gamma),
            Self::TwoCoverageMinusCoverageSq => 2.0 * coverage - coverage * coverage,
        }
    }

    #[inline(always)]
    pub fn color_from_coverage(self, coverage: f32) -> Color32 {
        let alpha = self.alpha_from_coverage(coverage);
        Color32::from_white_alpha(ecolor::linear_u8_from_linear_f32(alpha))
    }

    pub fn to_gamma(self) -> f32 {
        match self {
            Self::Off => 1.0,
            Self::Gamma(gamma) => gamma,
            Self::TwoCoverageMinusCoverageSq => 0.5, // approximately the same
        }
    }
}

// ----------------------------------------------------------------------------

#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[must_use = "The painter must take care of this"]
pub struct ImageDelta {
    pub image: ImageData,

    pub options: TextureOptions,

    pub pos: Option<[usize; 2]>,
}

impl ImageDelta {
    pub fn full(image: impl Into<ImageData>, options: TextureOptions) -> Self {
        Self {
            image: image.into(),
            options,
            pos: None,
        }
    }

    pub fn partial(pos: [usize; 2], image: impl Into<ImageData>, options: TextureOptions) -> Self {
        Self {
            image: image.into(),
            options,
            pos: Some(pos),
        }
    }

    pub fn is_whole(&self) -> bool {
        self.pos.is_none()
    }
}
