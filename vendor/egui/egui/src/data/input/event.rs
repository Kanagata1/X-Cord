use epaint::ColorImage;

use crate::MouseWheelSource;
use crate::{
    Key,
    emath::{Pos2, Vec2},
};

use super::{
    ImeEvent, Modifiers, MouseWheelUnit, PointerButton, TouchDeviceId, TouchId, TouchPhase,
};

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum Event {
    Copy,

    Cut,

    Paste(String),

    PasteImage(alloc::sync::Arc<ColorImage>),

    MiddleClickPaste {
        pos: Pos2,

        text: String,
    },

    Text(String),

    Key {
        key: Key,

        physical_key: Option<Key>,

        pressed: bool,

        repeat: bool,

        modifiers: Modifiers,
    },

    ModifiersChanged(Modifiers),

    PointerMoved(Pos2),

    MouseMoved(Vec2),

    PointerButton {
        pos: Pos2,

        button: PointerButton,

        pressed: bool,

        modifiers: Modifiers,
    },

    PointerGone,

    Zoom(f32),

    Rotate(f32),

    Ime(ImeEvent),

    Touch {
        device_id: TouchDeviceId,

        id: TouchId,

        phase: TouchPhase,

        pos: Pos2,

        force: Option<f32>,
    },

    MouseWheel {
        unit: MouseWheelUnit,

        delta: Vec2,

        phase: TouchPhase,

        source: MouseWheelSource,

        modifiers: Modifiers,
    },

    WindowFocused(bool),

    AccessKitActionRequest(accesskit::ActionRequest),
}
