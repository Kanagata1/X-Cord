use alloc::{collections::BTreeMap, sync::Arc};

use crate::text::{FontData, FontFamily, font_provider::FontProvider};

#[cfg(feature = "default_fonts")]
use crate::text::FontTweak;

#[cfg(feature = "default_fonts")]
use epaint_default_fonts::{EGUI_ICONS, HACK_REGULAR, UBUNTU_LIGHT};
#[cfg(feature = "monochrome_emoji_fonts")]
use epaint_default_fonts::{EMOJI_ICON, NOTO_EMOJI_REGULAR};

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct FontDefinitions {
    pub font_data: BTreeMap<String, Arc<FontData>>,

    pub families: BTreeMap<FontFamily, Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct FontInsert {
    pub name: String,

    pub data: FontData,

    pub families: Vec<InsertFontFamily>,
}

#[derive(Debug, Clone)]
pub struct InsertFontFamily {
    pub family: FontFamily,

    pub priority: FontPriority,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum FontPriority {
    Highest,

    Lowest,
}

impl FontInsert {
    pub fn new(name: &str, data: FontData, families: Vec<InsertFontFamily>) -> Self {
        Self {
            name: name.to_owned(),
            data,
            families,
        }
    }
}

impl Default for FontDefinitions {
    #[cfg(not(feature = "default_fonts"))]
    fn default() -> Self {
        Self::empty()
    }

    #[cfg(feature = "default_fonts")]
    fn default() -> Self {
        let mut font_data: BTreeMap<String, Arc<FontData>> = BTreeMap::new();

        let mut families = BTreeMap::new();

        font_data.insert(
            "Hack".to_owned(),
            Arc::new(FontData::from_static(HACK_REGULAR)),
        );

        font_data.insert(
            "Ubuntu-Light".to_owned(),
            Arc::new(FontData::from_static(UBUNTU_LIGHT)),
        );

        // The handful of icons in `egui::special_emojis`, which no platform font has:
        font_data.insert(
            "egui-icons".to_owned(),
            Arc::new(FontData::from_static(EGUI_ICONS).tweak(FontTweak {
                scale: 0.90, // Make smaller
                ..Default::default()
            })),
        );

        #[cfg(feature = "monochrome_emoji_fonts")]
        {
            // Some good looking emojis:
            font_data.insert(
                "NotoEmoji-Regular".to_owned(),
                Arc::new(FontData::from_static(NOTO_EMOJI_REGULAR).tweak(FontTweak {
                    scale: 0.81, // Make smaller
                    ..Default::default()
                })),
            );

            // Bigger emojis, and more. <http://jslegers.github.io/emoji-icon-font/>:
            font_data.insert(
                "emoji-icon-font".to_owned(),
                Arc::new(FontData::from_static(EMOJI_ICON).tweak(FontTweak {
                    scale: 0.90, // Make smaller
                    ..Default::default()
                })),
            );
        }

        // Last resort, after the fonts that cover the text of a script:
        let fallback_fonts: &[&str] = if cfg!(feature = "monochrome_emoji_fonts") {
            &["egui-icons", "NotoEmoji-Regular", "emoji-icon-font"]
        } else {
            &["egui-icons"]
        };
        let family = |fonts: &[&str]| -> Vec<String> {
            core::iter::chain(fonts, fallback_fonts)
                .map(|name| (*name).to_owned())
                .collect()
        };

        families.insert(
            FontFamily::Monospace,
            family(&[
                "Hack",
                "Ubuntu-Light", // fallback for √ etc
            ]),
        );
        families.insert(FontFamily::Proportional, family(&["Ubuntu-Light"]));

        Self {
            font_data,
            families,
        }
    }
}

impl FontDefinitions {
    pub fn empty() -> Self {
        let mut families = BTreeMap::new();
        families.insert(FontFamily::Monospace, vec![]);
        families.insert(FontFamily::Proportional, vec![]);

        Self {
            font_data: Default::default(),
            families,
        }
    }

    #[cfg(feature = "default_fonts")]
    pub fn builtin_font_names() -> &'static [&'static str] {
        if cfg!(feature = "monochrome_emoji_fonts") {
            &[
                "Ubuntu-Light",
                "egui-icons",
                "NotoEmoji-Regular",
                "emoji-icon-font",
                "Hack",
            ]
        } else {
            &["Ubuntu-Light", "egui-icons", "Hack"]
        }
    }

    #[cfg(not(feature = "default_fonts"))]
    pub fn builtin_font_names() -> &'static [&'static str] {
        &[]
    }
}

impl FontProvider for FontDefinitions {
    fn fonts_for_family(&self, family: &FontFamily) -> Vec<FontInsert> {
        let Some(font_names) = self.families.get(family) else {
            log::warn!("FontFamily::{family:?} is not bound to any fonts");
            return Vec::new();
        };

        font_names
            .iter()
            .map(|name| {
                let data = self.font_data.get(name).unwrap_or_else(|| {
                    let available: Vec<&String> = self.font_data.keys().collect();
                    panic!("No font data found for {name:?}. Configured fonts: {available:?}")
                });
                FontInsert {
                    name: name.clone(),
                    data: (**data).clone(),
                    families: Vec::new(),
                }
            })
            .collect()
    }
}
