
use core::ops::Range;

use epaint::text::CharIndex;

use crate::{OrderedViewportIdMap, RepaintCause, Role, ViewportOutput};

#[derive(Clone, Default)]
pub struct FullOutput {
    pub platform_output: PlatformOutput,

    pub textures_delta: epaint::textures::TexturesDelta,

    pub shapes: Vec<epaint::ClippedShape>,

    pub pixels_per_point: f32,

    pub viewport_output: OrderedViewportIdMap<ViewportOutput>,
}

impl FullOutput {
    pub fn append(&mut self, newer: Self) {
        use alloc::collections::btree_map::Entry;

        let Self {
            platform_output,
            textures_delta,
            shapes,
            pixels_per_point,
            viewport_output,
        } = newer;

        self.platform_output.append(platform_output);
        self.textures_delta.append(textures_delta);
        self.shapes = shapes; // Only paint the latest
        self.pixels_per_point = pixels_per_point; // Use latest

        for (id, new_viewport) in viewport_output {
            match self.viewport_output.entry(id) {
                Entry::Vacant(entry) => {
                    entry.insert(new_viewport);
                }
                Entry::Occupied(mut entry) => {
                    entry.get_mut().append(new_viewport);
                }
            }
        }
    }

    pub fn drop_without_applying_deltas(mut self) {
        self.textures_delta.clear();
    }
}

#[derive(Clone, Default)]
pub struct LogicOutput {
    pub platform_output: PlatformOutput,

    pub viewport_commands: OrderedViewportIdMap<Vec<crate::ViewportCommand>>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct IMEOutput {
    pub purpose: crate::IMEPurpose,

    pub rect: crate::Rect,

    pub cursor_rect: crate::Rect,

    pub should_interrupt_composition: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum OutputCommand {
    CopyText(String),

    TextSelectionSettled(String),

    CopyImage(crate::ColorImage),

    OpenUrl(OpenUrl),
}

#[derive(Default, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct PlatformOutput {
    pub commands: Vec<OutputCommand>,

    pub cursor_icon: CursorIcon,

    #[cfg_attr(feature = "serde", serde(skip))]
    pub cursor_image: Option<CustomCursorImage>,

    pub events: Vec<OutputEvent>,

    pub mutable_text_under_cursor: bool,

    pub ime: Option<IMEOutput>,

    pub accesskit_update: Option<accesskit::TreeUpdate>,

    pub num_completed_passes: usize,

    #[cfg_attr(feature = "serde", serde(skip))]
    pub request_discard_reasons: Vec<RepaintCause>,

    pub embedded_views: Vec<crate::EmbeddedViewOutput>,
}

impl PlatformOutput {
    pub fn events_description(&self) -> String {
        // only describe last event:
        if let Some(event) = self.events.iter().next_back() {
            match event {
                OutputEvent::Clicked(widget_info)
                | OutputEvent::DoubleClicked(widget_info)
                | OutputEvent::TripleClicked(widget_info)
                | OutputEvent::FocusGained(widget_info)
                | OutputEvent::TextSelectionChanged(widget_info)
                | OutputEvent::ValueChanged(widget_info) => {
                    return widget_info.description();
                }
            }
        }
        Default::default()
    }

    pub fn append(&mut self, newer: Self) {
        let Self {
            mut commands,
            cursor_icon,
            cursor_image,
            mut events,
            mutable_text_under_cursor,
            ime,
            accesskit_update,
            num_completed_passes,
            mut request_discard_reasons,
            embedded_views,
        } = newer;

        self.commands.append(&mut commands);
        self.cursor_icon = cursor_icon;
        self.cursor_image = cursor_image;
        self.events.append(&mut events);
        self.mutable_text_under_cursor = mutable_text_under_cursor;
        self.ime = ime.or(self.ime);
        self.num_completed_passes += num_completed_passes;
        self.request_discard_reasons
            .append(&mut request_discard_reasons);

        // egui produces a complete AccessKit tree for each frame, so overwrite rather than append:
        self.accesskit_update = accesskit_update;

        // Only the latest pass says where the views go.
        self.embedded_views = embedded_views;
    }

    pub fn take(&mut self) -> Self {
        let taken = core::mem::take(self);
        self.cursor_icon = taken.cursor_icon; // sticky between frames
        self.cursor_image = taken.cursor_image.clone(); // sticky between frames
        taken
    }

    pub fn requested_discard(&self) -> bool {
        !self.request_discard_reasons.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct OpenUrl {
    pub url: String,

    pub new_tab: bool,
}

impl OpenUrl {
    #[expect(clippy::needless_pass_by_value)]
    pub fn same_tab(url: impl ToString) -> Self {
        Self {
            url: url.to_string(),
            new_tab: false,
        }
    }

    #[expect(clippy::needless_pass_by_value)]
    pub fn new_tab(url: impl ToString) -> Self {
        Self {
            url: url.to_string(),
            new_tab: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum UserAttentionType {
    Critical,

    Informational,

    Reset,
}

#[derive(Clone, PartialEq, Eq)]
pub struct CustomCursorImage {
    pub rgba: alloc::sync::Arc<[u8]>,
    pub size: [u16; 2],
    pub hotspot: [u16; 2],
}

impl core::fmt::Debug for CustomCursorImage {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("CustomCursorImage")
            .field("size", &self.size)
            .field("hotspot", &self.hotspot)
            .field("rgba_len", &self.rgba.len())
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum CursorIcon {
    #[default]
    Default,

    None,

    // ------------------------------------
    // Links and status:
    ContextMenu,

    Help,

    PointingHand,

    Progress,

    Wait,

    // ------------------------------------
    // Selection:
    Cell,

    Crosshair,

    Text,

    VerticalText,

    // ------------------------------------
    // Drag-and-drop:
    Alias,

    Copy,

    Move,

    NoDrop,

    NotAllowed,

    Grab,

    Grabbing,

    // ------------------------------------
    AllScroll,

    // ------------------------------------
    // Resizing in two directions:
    ResizeHorizontal,

    ResizeNeSw,

    ResizeNwSe,

    ResizeVertical,

    // ------------------------------------
    // Resizing in one direction:
    ResizeEast,

    ResizeSouthEast,

    ResizeSouth,

    ResizeSouthWest,

    ResizeWest,

    ResizeNorthWest,

    ResizeNorth,

    ResizeNorthEast,

    // ------------------------------------
    ResizeColumn,

    ResizeRow,

    // ------------------------------------
    // Zooming:
    ZoomIn,

    ZoomOut,
}

impl CursorIcon {
    pub const ALL: [Self; 35] = [
        Self::Default,
        Self::None,
        Self::ContextMenu,
        Self::Help,
        Self::PointingHand,
        Self::Progress,
        Self::Wait,
        Self::Cell,
        Self::Crosshair,
        Self::Text,
        Self::VerticalText,
        Self::Alias,
        Self::Copy,
        Self::Move,
        Self::NoDrop,
        Self::NotAllowed,
        Self::Grab,
        Self::Grabbing,
        Self::AllScroll,
        Self::ResizeHorizontal,
        Self::ResizeNeSw,
        Self::ResizeNwSe,
        Self::ResizeVertical,
        Self::ResizeEast,
        Self::ResizeSouthEast,
        Self::ResizeSouth,
        Self::ResizeSouthWest,
        Self::ResizeWest,
        Self::ResizeNorthWest,
        Self::ResizeNorth,
        Self::ResizeNorthEast,
        Self::ResizeColumn,
        Self::ResizeRow,
        Self::ZoomIn,
        Self::ZoomOut,
    ];
}

#[derive(Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum OutputEvent {
    Clicked(WidgetInfo),

    DoubleClicked(WidgetInfo),

    TripleClicked(WidgetInfo),

    FocusGained(WidgetInfo),

    TextSelectionChanged(WidgetInfo),

    ValueChanged(WidgetInfo),
}

impl OutputEvent {
    pub fn widget_info(&self) -> &WidgetInfo {
        match self {
            Self::Clicked(info)
            | Self::DoubleClicked(info)
            | Self::TripleClicked(info)
            | Self::FocusGained(info)
            | Self::TextSelectionChanged(info)
            | Self::ValueChanged(info) => info,
        }
    }
}

impl core::fmt::Debug for OutputEvent {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Clicked(wi) => write!(f, "Clicked({wi:?})"),
            Self::DoubleClicked(wi) => write!(f, "DoubleClicked({wi:?})"),
            Self::TripleClicked(wi) => write!(f, "TripleClicked({wi:?})"),
            Self::FocusGained(wi) => write!(f, "FocusGained({wi:?})"),
            Self::TextSelectionChanged(wi) => write!(f, "TextSelectionChanged({wi:?})"),
            Self::ValueChanged(wi) => write!(f, "ValueChanged({wi:?})"),
        }
    }
}

#[derive(Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct WidgetInfo {
    pub role: Role,

    pub enabled: bool,

    pub label: Option<String>,

    pub current_text_value: Option<String>,

    pub prev_text_value: Option<String>,

    pub selected: Option<bool>,

    pub value: Option<f64>,

    pub text_selection: Option<Range<CharIndex>>,

    pub hint_text: Option<String>,
}

impl core::fmt::Debug for WidgetInfo {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let Self {
            role,
            enabled,
            label,
            current_text_value: text_value,
            prev_text_value,
            selected,
            value,
            text_selection,
            hint_text,
        } = self;

        let mut s = f.debug_struct("WidgetInfo");

        s.field("role", role);

        if !enabled {
            s.field("enabled", enabled);
        }

        if let Some(label) = label {
            s.field("label", label);
        }
        if let Some(text_value) = text_value {
            s.field("text_value", text_value);
        }
        if let Some(prev_text_value) = prev_text_value {
            s.field("prev_text_value", prev_text_value);
        }
        if let Some(selected) = selected {
            s.field("selected", selected);
        }
        if let Some(value) = value {
            s.field("value", value);
        }
        if let Some(text_selection) = text_selection {
            s.field("text_selection", text_selection);
        }
        if let Some(hint_text) = hint_text {
            s.field("hint_text", hint_text);
        }

        s.finish()
    }
}

pub fn role_description(role: Role) -> String {
    if role == Role::Unknown {
        return String::new();
    }

    let mut description = String::new();
    for ch in format!("{role:?}").chars() {
        if ch.is_ascii_uppercase() && !description.is_empty() {
            description.push(' ');
        }
        description.push(ch.to_ascii_lowercase());
    }
    description
}

impl WidgetInfo {
    pub fn new(role: Role) -> Self {
        Self {
            role,
            enabled: true,
            label: None,
            current_text_value: None,
            prev_text_value: None,
            selected: None,
            value: None,
            text_selection: None,
            hint_text: None,
        }
    }

    #[expect(clippy::needless_pass_by_value)]
    pub fn labeled(role: Role, enabled: bool, label: impl ToString) -> Self {
        Self {
            enabled,
            label: Some(label.to_string()),
            ..Self::new(role)
        }
    }

    #[expect(clippy::needless_pass_by_value)]
    pub fn selected(role: Role, enabled: bool, selected: bool, label: impl ToString) -> Self {
        Self {
            enabled,
            label: Some(label.to_string()),
            selected: Some(selected),
            ..Self::new(role)
        }
    }

    pub fn drag_value(enabled: bool, value: f64) -> Self {
        Self {
            enabled,
            value: Some(value),
            ..Self::new(Role::SpinButton)
        }
    }

    #[expect(clippy::needless_pass_by_value)]
    pub fn slider(enabled: bool, value: f64, label: impl ToString) -> Self {
        let label = label.to_string();
        Self {
            enabled,
            label: if label.is_empty() { None } else { Some(label) },
            value: Some(value),
            ..Self::new(Role::Slider)
        }
    }

    #[expect(clippy::needless_pass_by_value)]
    pub fn text_edit(
        enabled: bool,
        prev_text_value: impl ToString,
        text_value: impl ToString,
        hint_text: impl ToString,
    ) -> Self {
        let text_value = text_value.to_string();
        let prev_text_value = prev_text_value.to_string();
        let hint_text = hint_text.to_string();
        let prev_text_value = if text_value == prev_text_value {
            None
        } else {
            Some(prev_text_value)
        };
        Self {
            enabled,
            current_text_value: Some(text_value),
            prev_text_value,
            hint_text: Some(hint_text),
            ..Self::new(Role::TextInput)
        }
    }

    #[expect(clippy::needless_pass_by_value)]
    pub fn text_selection_changed(
        enabled: bool,
        text_selection: Range<CharIndex>,
        current_text_value: impl ToString,
    ) -> Self {
        Self {
            enabled,
            text_selection: Some(text_selection),
            current_text_value: Some(current_text_value.to_string()),
            ..Self::new(Role::TextInput)
        }
    }

    pub fn description(&self) -> String {
        let Self {
            role,
            enabled,
            label,
            current_text_value: text_value,
            prev_text_value: _,
            selected,
            value,
            text_selection: _,
            hint_text: _,
        } = self;

        let mut description = role_description(*role);

        if let Some(selected) = selected {
            if *role == Role::CheckBox {
                let state = if *selected { "checked" } else { "unchecked" };
                description = format!("{state} {description}");
            } else {
                description += if *selected { "selected" } else { "" };
            }
        }

        if let Some(label) = label {
            description = format!("{label}: {description}");
        }

        if role == &Role::TextInput {
            let text = if let Some(text_value) = text_value {
                if text_value.is_empty() {
                    "blank".into()
                } else {
                    text_value.clone()
                }
            } else {
                "blank".into()
            };
            description = format!("{text}: {description}");
        }

        if let Some(value) = value {
            description += " ";
            description += &value.to_string();
        }

        if !enabled {
            description += ": disabled";
        }
        description.trim().to_owned()
    }
}
