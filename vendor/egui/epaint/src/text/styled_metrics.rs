#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct LocationHash(u64);

impl nohash_hasher::IsEnabled for LocationHash {}

impl LocationHash {
    #[inline]
    pub fn new(location: &skrifa::instance::Location) -> Self {
        if location.coords().is_empty() {
            // Fast path for the (common) default-coords case.
            Self(0)
        } else {
            Self(crate::util::hash(location))
        }
    }
}

// ----------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Default)]
pub struct StyledMetrics {
    pub pixels_per_point: f32,

    pub px_scale_factor: f32,

    pub scale: f32,

    pub y_offset_in_points: f32,

    pub ascent: f32,

    pub row_height: f32,

    pub location: skrifa::instance::Location,

    pub(crate) location_hash: LocationHash,
}

impl StyledMetrics {
    pub fn without_font(pixels_per_point: f32, font_size: f32) -> Self {
        use emath::GuiRounding as _;
        let ascent = (0.8 * font_size).round_ui();
        Self {
            pixels_per_point,
            px_scale_factor: 0.0,
            scale: font_size * pixels_per_point,
            y_offset_in_points: 0.0,
            ascent,
            row_height: (1.2 * font_size).round_ui().max(ascent),
            location: Default::default(),
            location_hash: Default::default(),
        }
    }
}
