use alloc::{borrow::Cow, sync::Arc};
use core::{slice::Iter, time::Duration};

use emath::{Align, Float as _, GuiRounding as _, NumExt as _, Rot2};
use epaint::{
    RectShape,
    text::{LayoutJob, TextFormat, TextWrapping},
};

use crate::{
    Color32, Context, CornerRadius, Id, Mesh, Painter, Rect, Response, Role, Sense, Shape, Spinner,
    TextStyle, TextureOptions, Ui, Vec2, Widget, WidgetInfo,
    load::{Bytes, SizeHint, SizedTexture, TextureLoadResult, TexturePoll},
    pos2,
};

#[must_use = "You should put this widget in a ui with `ui.add(widget);`"]
#[derive(Debug, Clone)]
pub struct Image<'a> {
    source: ImageSource<'a>,
    texture_options: TextureOptions,
    image_options: ImageOptions,
    sense: Sense,
    size: ImageSize,
    pub(crate) show_loading_spinner: Option<bool>,
    pub(crate) alt_text: Option<String>,
}

impl<'a> Image<'a> {
    pub fn new(source: impl Into<ImageSource<'a>>) -> Self {
        fn new_mono(source: ImageSource<'_>) -> Image<'_> {
            let size = if let ImageSource::Texture(tex) = &source {
                // User is probably expecting their texture to have
                // the exact size of the provided `SizedTexture`.
                ImageSize {
                    maintain_aspect_ratio: true,
                    max_size: Vec2::INFINITY,
                    fit: ImageFit::Exact(tex.size),
                }
            } else {
                Default::default()
            };

            Image {
                source,
                texture_options: Default::default(),
                image_options: Default::default(),
                sense: Sense::hover(),
                size,
                show_loading_spinner: None,
                alt_text: None,
            }
        }

        new_mono(source.into())
    }

    pub fn from_uri(uri: impl Into<Cow<'a, str>>) -> Self {
        Self::new(ImageSource::Uri(uri.into()))
    }

    pub fn from_texture(texture: impl Into<SizedTexture>) -> Self {
        Self::new(ImageSource::Texture(texture.into()))
    }

    pub fn from_bytes(uri: impl Into<Cow<'static, str>>, bytes: impl Into<Bytes>) -> Self {
        Self::new(ImageSource::Bytes {
            uri: uri.into(),
            bytes: bytes.into(),
        })
    }

    #[inline]
    pub fn texture_options(mut self, texture_options: TextureOptions) -> Self {
        self.texture_options = texture_options;
        self
    }

    #[inline]
    pub fn max_width(mut self, width: f32) -> Self {
        self.size.max_size.x = width;
        self
    }

    #[inline]
    pub fn max_height(mut self, height: f32) -> Self {
        self.size.max_size.y = height;
        self
    }

    #[inline]
    pub fn max_size(mut self, size: Vec2) -> Self {
        self.size.max_size = size;
        self
    }

    #[inline]
    pub fn maintain_aspect_ratio(mut self, value: bool) -> Self {
        self.size.maintain_aspect_ratio = value;
        self
    }

    #[inline]
    pub fn fit_to_original_size(mut self, scale: f32) -> Self {
        self.size.fit = ImageFit::Original { scale };
        self
    }

    #[inline]
    pub fn fit_to_exact_size(mut self, size: Vec2) -> Self {
        self.size.fit = ImageFit::Exact(size);
        self
    }

    #[inline]
    pub fn fit_to_fraction(mut self, fraction: Vec2) -> Self {
        self.size.fit = ImageFit::Fraction(fraction);
        self
    }

    #[inline]
    pub fn shrink_to_fit(self) -> Self {
        self.fit_to_fraction(Vec2::new(1.0, 1.0))
    }

    #[inline]
    pub fn sense(mut self, sense: Sense) -> Self {
        self.sense = sense;
        self
    }

    #[inline]
    pub fn uv(mut self, uv: impl Into<Rect>) -> Self {
        self.image_options.uv = uv.into();
        self
    }

    #[inline]
    pub fn bg_fill(mut self, bg_fill: impl Into<Color32>) -> Self {
        self.image_options.bg_fill = bg_fill.into();
        self
    }

    #[inline]
    pub fn tint(mut self, tint: impl Into<Color32>) -> Self {
        self.image_options.tint = tint.into();
        self
    }

    #[inline]
    pub fn rotate(mut self, angle: f32, origin: Vec2) -> Self {
        self.image_options.rotation = Some((Rot2::from_angle(angle), origin));
        self.image_options.corner_radius = CornerRadius::ZERO; // incompatible with rotation
        self
    }

    #[inline]
    pub fn corner_radius(mut self, corner_radius: impl Into<CornerRadius>) -> Self {
        self.image_options.corner_radius = corner_radius.into();
        if self.image_options.corner_radius != CornerRadius::ZERO {
            self.image_options.rotation = None; // incompatible with rounding
        }
        self
    }

    #[inline]
    pub fn show_loading_spinner(mut self, show: bool) -> Self {
        self.show_loading_spinner = Some(show);
        self
    }

    #[inline]
    pub fn alt_text(mut self, label: impl Into<String>) -> Self {
        self.alt_text = Some(label.into());
        self
    }
}

impl<'a, T: Into<ImageSource<'a>>> From<T> for Image<'a> {
    fn from(value: T) -> Self {
        Image::new(value)
    }
}

impl<'a> Image<'a> {
    #[inline]
    pub fn calc_size(&self, available_size: Vec2, image_source_size: Option<Vec2>) -> Vec2 {
        let image_source_size = image_source_size.unwrap_or(Vec2::splat(24.0)); // Fallback for still-loading textures, or failure to load.
        self.size.calc_size(available_size, image_source_size)
    }

    pub fn load_and_calc_size(&self, ui: &Ui, available_size: Vec2) -> Option<Vec2> {
        let image_size = self.load_for_size(ui.ctx(), available_size).ok()?.size()?;
        Some(self.size.calc_size(available_size, image_size))
    }

    #[inline]
    pub fn size(&self) -> Option<Vec2> {
        match &self.source {
            ImageSource::Texture(texture) => Some(texture.size),
            ImageSource::Uri(_) | ImageSource::Bytes { .. } => None,
        }
    }

    #[inline]
    pub(crate) fn texture_id(&self) -> Option<epaint::TextureId> {
        match &self.source {
            ImageSource::Texture(texture) => Some(texture.id),
            ImageSource::Uri(_) | ImageSource::Bytes { .. } => None,
        }
    }

    #[inline]
    pub fn uri(&self) -> Option<&str> {
        let uri = self.source.uri()?;

        if let Ok((gif_uri, _index)) = decode_animated_image_uri(uri) {
            Some(gif_uri)
        } else {
            Some(uri)
        }
    }

    #[inline]
    pub fn image_options(&self) -> &ImageOptions {
        &self.image_options
    }

    #[inline]
    pub fn source(&'a self, ctx: &Context) -> ImageSource<'a> {
        match &self.source {
            ImageSource::Uri(uri) if is_animated_image_uri(uri) => {
                let frame_uri =
                    encode_animated_image_uri(uri, animated_image_frame_index(ctx, uri));
                ImageSource::Uri(Cow::Owned(frame_uri))
            }

            ImageSource::Bytes { uri, bytes } if are_animated_image_bytes(bytes) => {
                let frame_uri =
                    encode_animated_image_uri(uri, animated_image_frame_index(ctx, uri));
                ctx.include_bytes(uri.clone(), bytes.clone());
                ImageSource::Uri(Cow::Owned(frame_uri))
            }
            _ => self.source.clone(),
        }
    }

    pub fn load_for_size(&self, ctx: &Context, available_size: Vec2) -> TextureLoadResult {
        let size_hint = self.size.hint(available_size, ctx.pixels_per_point());
        self.source(ctx)
            .clone()
            .load(ctx, self.texture_options, size_hint)
    }

    #[inline]
    pub fn paint_at(&self, ui: &Ui, rect: Rect) {
        let pixels_per_point = ui.pixels_per_point();

        let rect = rect.round_to_pixels(pixels_per_point);

        // Load exactly the size of the rectangle we are painting to.
        // This is important for getting crisp SVG:s.
        let pixel_size = (pixels_per_point * rect.size()).round();

        let texture = self.source(ui.ctx()).clone().load(
            ui.ctx(),
            self.texture_options,
            SizeHint::Size {
                width: pixel_size.x as _,
                height: pixel_size.y as _,
                maintain_aspect_ratio: false, // no - just get exactly what we asked for
            },
        );

        paint_texture_load_result(
            ui,
            &texture,
            rect,
            self.show_loading_spinner,
            &self.image_options,
            self.alt_text.as_deref(),
        );
    }
}

impl Widget for Image<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let tlr = self.load_for_size(ui.ctx(), ui.available_size());
        let image_source_size = tlr.as_ref().ok().and_then(|t| t.size());
        let ui_size = if tlr.is_err() && !matches!(self.size.fit, ImageFit::Exact(_)) {
            // Scaling the fallback size up to fit the available space would leave a big empty
            // area around the error message, so take only the space the message needs.
            let max_size = ui.available_size().min(self.size.max_size);
            error_galley(ui, self.alt_text.as_deref(), max_size.x)
                .size()
                .min(max_size)
        } else {
            self.calc_size(ui.available_size(), image_source_size)
        };

        let (rect, response) = ui.allocate_exact_size(ui_size, self.sense);
        response.widget_info(|| {
            let mut info = WidgetInfo::new(Role::Image);
            info.label = self.alt_text.clone();
            info
        });
        if ui.is_rect_visible(rect) {
            paint_texture_load_result(
                ui,
                &tlr,
                rect,
                self.show_loading_spinner,
                &self.image_options,
                self.alt_text.as_deref(),
            );
        }
        texture_load_result_response(&self.source(ui.ctx()), &tlr, response)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ImageSize {
    pub maintain_aspect_ratio: bool,

    pub max_size: Vec2,

    pub fit: ImageFit,
}

#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum ImageFit {
    Original { scale: f32 },

    Fraction(Vec2),

    Exact(Vec2),
}

impl ImageFit {
    pub fn resolve(self, available_size: Vec2, image_size: Vec2) -> Vec2 {
        match self {
            Self::Original { scale } => image_size * scale,
            Self::Fraction(fract) => available_size * fract,
            Self::Exact(size) => size,
        }
    }
}

impl ImageSize {
    pub fn hint(&self, available_size: Vec2, pixels_per_point: f32) -> SizeHint {
        let Self {
            maintain_aspect_ratio,
            max_size,
            fit,
        } = *self;

        let point_size = match fit {
            ImageFit::Original { scale } => {
                return SizeHint::Scale((pixels_per_point * scale).ord());
            }
            ImageFit::Fraction(fract) => available_size * fract,
            ImageFit::Exact(size) => size,
        };
        let point_size = point_size.at_most(max_size);

        let pixel_size = pixels_per_point * point_size;

        // `inf` on an axis means "any value"
        match (pixel_size.x.is_finite(), pixel_size.y.is_finite()) {
            (true, true) => SizeHint::Size {
                width: pixel_size.x.round() as u32,
                height: pixel_size.y.round() as u32,
                maintain_aspect_ratio,
            },
            (true, false) => SizeHint::Width(pixel_size.x.round() as u32),
            (false, true) => SizeHint::Height(pixel_size.y.round() as u32),
            (false, false) => SizeHint::Scale(pixels_per_point.ord()),
        }
    }

    pub fn calc_size(&self, available_size: Vec2, image_source_size: Vec2) -> Vec2 {
        let Self {
            maintain_aspect_ratio,
            max_size,
            fit,
        } = *self;
        match fit {
            ImageFit::Original { scale } => {
                let image_size = scale * image_source_size;
                if image_size.x <= max_size.x && image_size.y <= max_size.y {
                    image_size
                } else {
                    scale_to_fit(image_size, max_size, maintain_aspect_ratio)
                }
            }
            ImageFit::Fraction(fract) => {
                let scale_to_size = (available_size * fract).min(max_size);
                scale_to_fit(image_source_size, scale_to_size, maintain_aspect_ratio)
            }
            ImageFit::Exact(size) => {
                let scale_to_size = size.min(max_size);
                scale_to_fit(image_source_size, scale_to_size, maintain_aspect_ratio)
            }
        }
    }
}

// TODO(jprochazk): unit-tests
fn scale_to_fit(image_size: Vec2, available_size: Vec2, maintain_aspect_ratio: bool) -> Vec2 {
    if maintain_aspect_ratio {
        let ratio_x = available_size.x / image_size.x;
        let ratio_y = available_size.y / image_size.y;
        let ratio = if ratio_x < ratio_y { ratio_x } else { ratio_y };
        let ratio = if ratio.is_finite() { ratio } else { 1.0 };
        image_size * ratio
    } else {
        available_size
    }
}

impl Default for ImageSize {
    #[inline]
    fn default() -> Self {
        Self {
            max_size: Vec2::INFINITY,
            fit: ImageFit::Fraction(Vec2::new(1.0, 1.0)),
            maintain_aspect_ratio: true,
        }
    }
}

#[derive(Clone)]
pub enum ImageSource<'a> {
    Uri(Cow<'a, str>),

    Texture(SizedTexture),

    Bytes {
        uri: Cow<'static, str>,

        bytes: Bytes,
    },
}

impl core::fmt::Debug for ImageSource<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ImageSource::Bytes { uri, .. } | ImageSource::Uri(uri) => uri.as_ref().fmt(f),
            ImageSource::Texture(st) => st.id.fmt(f),
        }
    }
}

impl ImageSource<'_> {
    #[inline]
    pub fn texture_size(&self) -> Option<Vec2> {
        match self {
            ImageSource::Texture(texture) => Some(texture.size),
            ImageSource::Uri(_) | ImageSource::Bytes { .. } => None,
        }
    }

    pub fn load(
        self,
        ctx: &Context,
        texture_options: TextureOptions,
        size_hint: SizeHint,
    ) -> TextureLoadResult {
        match self {
            Self::Texture(texture) => Ok(TexturePoll::Ready { texture }),
            Self::Uri(uri) => ctx.try_load_texture(uri.as_ref(), texture_options, size_hint),
            Self::Bytes { uri, bytes } => {
                ctx.include_bytes(uri.clone(), bytes);
                ctx.try_load_texture(uri.as_ref(), texture_options, size_hint)
            }
        }
    }

    pub fn uri(&self) -> Option<&str> {
        match self {
            ImageSource::Bytes { uri, .. } | ImageSource::Uri(uri) => Some(uri),
            ImageSource::Texture(_) => None,
        }
    }
}

pub fn paint_texture_load_result(
    ui: &Ui,
    tlr: &TextureLoadResult,
    rect: Rect,
    show_loading_spinner: Option<bool>,
    options: &ImageOptions,
    alt_text: Option<&str>,
) {
    match tlr {
        Ok(TexturePoll::Ready { texture }) => {
            paint_texture_at(ui.painter(), rect, options, texture);
        }
        Ok(TexturePoll::Pending { .. }) => {
            let show_loading_spinner =
                show_loading_spinner.unwrap_or_else(|| ui.visuals().image_loading_spinners);
            if show_loading_spinner {
                Spinner::new().paint_at(ui, rect);
            }
        }
        Err(_) => {
            let galley = error_galley(ui, alt_text, rect.width());
            ui.painter().galley(
                rect.center() - Vec2::Y * galley.size().y * 0.5,
                galley,
                ui.visuals().text_color(),
            );
        }
    }
}

fn error_galley(ui: &Ui, alt_text: Option<&str>, max_width: f32) -> Arc<epaint::Galley> {
    let font_id = TextStyle::Body.resolve(ui.style());
    let mut job = LayoutJob {
        wrap: TextWrapping::truncate_at_width(max_width),
        halign: Align::Center,
        ..Default::default()
    };
    job.append(
        "⚠️",
        0.0,
        TextFormat::simple(font_id.clone(), ui.visuals().error_fg_color),
    );
    if let Some(alt_text) = alt_text {
        job.append(
            alt_text,
            ui.spacing().item_spacing.x,
            TextFormat::simple(font_id, ui.visuals().text_color()),
        );
    }
    ui.painter().layout_job(job)
}

pub fn texture_load_result_response(
    source: &ImageSource<'_>,
    tlr: &TextureLoadResult,
    response: Response,
) -> Response {
    match tlr {
        Ok(TexturePoll::Ready { .. }) => response,
        Ok(TexturePoll::Pending { .. }) => {
            let uri = source.uri().unwrap_or("image");
            response.on_hover_text(format!("Loading {uri}…"))
        }
        Err(err) => {
            let uri = source.uri().unwrap_or("image");
            response.on_hover_text(format!("Failed loading {uri}: {err}"))
        }
    }
}

impl<'a> From<&'a str> for ImageSource<'a> {
    #[inline]
    fn from(value: &'a str) -> Self {
        Self::Uri(value.into())
    }
}

impl<'a> From<&'a String> for ImageSource<'a> {
    #[inline]
    fn from(value: &'a String) -> Self {
        Self::Uri(value.as_str().into())
    }
}

impl From<String> for ImageSource<'static> {
    fn from(value: String) -> Self {
        Self::Uri(value.into())
    }
}

impl<'a> From<&'a Cow<'a, str>> for ImageSource<'a> {
    #[inline]
    fn from(value: &'a Cow<'a, str>) -> Self {
        Self::Uri(value.clone())
    }
}

impl<'a> From<Cow<'a, str>> for ImageSource<'a> {
    #[inline]
    fn from(value: Cow<'a, str>) -> Self {
        Self::Uri(value)
    }
}

impl<T: Into<Bytes>> From<(&'static str, T)> for ImageSource<'static> {
    #[inline]
    fn from((uri, bytes): (&'static str, T)) -> Self {
        Self::Bytes {
            uri: uri.into(),
            bytes: bytes.into(),
        }
    }
}

impl<T: Into<Bytes>> From<(Cow<'static, str>, T)> for ImageSource<'static> {
    #[inline]
    fn from((uri, bytes): (Cow<'static, str>, T)) -> Self {
        Self::Bytes {
            uri,
            bytes: bytes.into(),
        }
    }
}

impl<T: Into<Bytes>> From<(String, T)> for ImageSource<'static> {
    #[inline]
    fn from((uri, bytes): (String, T)) -> Self {
        Self::Bytes {
            uri: uri.into(),
            bytes: bytes.into(),
        }
    }
}

impl<T: Into<SizedTexture>> From<T> for ImageSource<'static> {
    fn from(value: T) -> Self {
        Self::Texture(value.into())
    }
}

#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct ImageOptions {
    pub uv: Rect,

    pub bg_fill: Color32,

    pub tint: Color32,

    pub rotation: Option<(Rot2, Vec2)>,

    pub corner_radius: CornerRadius,
}

impl Default for ImageOptions {
    fn default() -> Self {
        Self {
            uv: Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            bg_fill: Default::default(),
            tint: Color32::WHITE,
            rotation: None,
            corner_radius: CornerRadius::ZERO,
        }
    }
}

pub fn paint_texture_at(
    painter: &Painter,
    rect: Rect,
    options: &ImageOptions,
    texture: &SizedTexture,
) {
    if options.bg_fill != Default::default() {
        painter.add(RectShape::filled(
            rect,
            options.corner_radius,
            options.bg_fill,
        ));
    }

    match options.rotation {
        Some((rot, origin)) => {
            // TODO(emilk): implement this using `PathShape` (add texture support to it).
            // This will also give us anti-aliasing of rotated images.
            debug_assert!(
                options.corner_radius == CornerRadius::ZERO,
                "Image had both rounding and rotation. Please pick only one"
            );

            let mut mesh = Mesh::with_texture(texture.id);
            mesh.add_rect_with_uv(rect, options.uv, options.tint);
            mesh.rotate(rot, rect.min + origin * rect.size());
            painter.add(Shape::mesh(mesh));
        }
        None => {
            painter.add(
                RectShape::filled(rect, options.corner_radius, options.tint)
                    .with_texture(texture.id, options.uv),
            );
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct FrameDurations(Arc<Vec<Duration>>);

impl FrameDurations {
    pub fn new(durations: Vec<Duration>) -> Self {
        Self(Arc::new(durations))
    }

    pub fn all(&self) -> Iter<'_, Duration> {
        self.0.iter()
    }
}

fn encode_animated_image_uri(uri: &str, frame_index: usize) -> String {
    format!("{uri}#{frame_index}")
}

pub fn decode_animated_image_uri(uri: &str) -> Result<(&str, usize), String> {
    let (uri, index) = uri
        .rsplit_once('#')
        .ok_or("Failed to find index separator '#'")?;
    let index: usize = index.parse().map_err(|_err| {
        format!("Failed to parse animated image frame index: {index:?} is not an integer")
    })?;
    Ok((uri, index))
}

fn animated_image_frame_index(ctx: &Context, uri: &str) -> usize {
    let now = ctx.input(|input| Duration::from_secs_f64(input.time));

    let durations: Option<FrameDurations> = ctx.data(|data| data.get_temp(Id::unique(uri)));

    if let Some(durations) = durations {
        let frames: Duration = durations.all().sum();
        let pos_ms = now.as_millis() % frames.as_millis().max(1);

        let mut cumulative_ms = 0;

        for (index, duration) in durations.all().enumerate() {
            cumulative_ms += duration.as_millis();

            if pos_ms < cumulative_ms {
                let ms_until_next_frame = cumulative_ms - pos_ms;
                ctx.request_repaint_after(Duration::from_millis(ms_until_next_frame as u64));
                return index;
            }
        }
    }

    0
}

fn is_gif_uri(uri: &str) -> bool {
    crate::load::has_extension(uri, "gif")
}

pub fn has_gif_magic_header(bytes: &[u8]) -> bool {
    bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
}

fn is_webp_uri(uri: &str) -> bool {
    crate::load::has_extension(uri, "webp")
}

pub fn has_webp_header(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
}

fn is_animated_image_uri(uri: &str) -> bool {
    is_gif_uri(uri) || is_webp_uri(uri)
}

fn are_animated_image_bytes(bytes: &[u8]) -> bool {
    has_gif_magic_header(bytes) || has_webp_header(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_that_fails_to_load_takes_only_the_space_of_its_error_message() {
        crate::__run_test_ui(|ui| {
            let available_width = ui.available_width();
            let response = ui.add(
                Image::new("does-not-exist.png")
                    .alt_text("alt text")
                    .max_width(available_width),
            );
            let size = response.rect.size();
            assert!(size.x < available_width / 2.0, "{size:?}");
            assert!(
                size.y < 2.0 * ui.text_style_height(&TextStyle::Body),
                "{size:?}"
            );

            let exact_size = Vec2::splat(100.0);
            let response = ui.add(Image::new("does-not-exist.png").fit_to_exact_size(exact_size));
            assert_eq!(response.rect.size(), exact_size);
        });
    }
}
