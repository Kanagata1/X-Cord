#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum ImeEvent {
    #[deprecated = "No longer used by egui"]
    Enabled,

    Preedit {
        text: String,
        active_range_chars: Option<core::ops::Range<usize>>,
    },

    Commit(String),

    DeleteSurrounding {
        before_chars: usize,
        after_chars: usize,
    },

    #[deprecated = "No longer used by egui"]
    Disabled,
}
