use alloc::sync::Arc;

use emath::Rangef;

use crate::text::{FontTweak, Tag};

pub type Blob = Arc<dyn AsRef<[u8]> + Send + Sync>;

#[derive(Clone)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct FontData {
    #[cfg_attr(feature = "serde", serde(with = "blob_serde"))]
    pub font: Blob,

    pub index: u32,

    pub tweak: FontTweak,
}

impl FontData {
    pub fn from_static(font: &'static [u8]) -> Self {
        Self::from_blob(Arc::new(font), 0)
    }

    pub fn from_owned(font: Vec<u8>) -> Self {
        Self::from_blob(Arc::new(font), 0)
    }

    pub fn from_blob(font: Blob, index: u32) -> Self {
        Self {
            font,
            index,
            tweak: Default::default(),
        }
    }

    #[inline]
    pub fn bytes(&self) -> &[u8] {
        (*self.font).as_ref()
    }

    pub fn tweak(self, tweak: FontTweak) -> Self {
        Self { tweak, ..self }
    }

    pub fn variation_axes(&self) -> Vec<FontVariationAxis> {
        use skrifa::MetadataProvider as _;

        let Ok(font) = skrifa::FontRef::from_index(self.bytes(), self.index) else {
            return Vec::new();
        };

        font.axes()
            .iter()
            .map(|axis| FontVariationAxis {
                tag: axis.tag(),
                name: font
                    .localized_strings(axis.name_id())
                    .english_or_first()
                    .map(|name| name.chars().collect()),
                range: Rangef::new(axis.min_value(), axis.max_value()),
                default: axis.default_value(),
                hidden: axis.is_hidden(),
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FontVariationAxis {
    pub tag: Tag,

    pub name: Option<String>,

    pub range: Rangef,

    pub default: f32,

    pub hidden: bool,
}

impl AsRef<[u8]> for FontData {
    fn as_ref(&self) -> &[u8] {
        self.bytes()
    }
}

impl PartialEq for FontData {
    fn eq(&self, other: &Self) -> bool {
        let Self { font, index, tweak } = self;
        *index == other.index
            && *tweak == other.tweak
            && (Arc::ptr_eq(font, &other.font) || self.bytes() == other.bytes())
    }
}

impl core::fmt::Debug for FontData {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let Self { font, index, tweak } = self;
        f.debug_struct("FontData")
            .field("font", &format_args!("{} bytes", (**font).as_ref().len()))
            .field("index", index)
            .field("tweak", tweak)
            .finish()
    }
}

#[cfg(feature = "serde")]
mod blob_serde {
    use super::{Arc, Blob};

    pub fn serialize<S: serde::Serializer>(blob: &Blob, serializer: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize((**blob).as_ref(), serializer)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Blob, D::Error> {
        let bytes: Vec<u8> = serde::Deserialize::deserialize(deserializer)?;
        Ok(Arc::new(bytes))
    }
}
