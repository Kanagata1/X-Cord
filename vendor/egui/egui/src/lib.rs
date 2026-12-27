#![cfg_attr(feature = "document-features", doc = document_features::document_features!())]

#![expect(clippy::float_cmp)]
#![expect(clippy::manual_range_contains)]
#![warn(clippy::std_instead_of_alloc)]

extern crate alloc;

pub mod accessibility;
mod animation_manager;
mod atomics;
pub mod cache;
pub mod containers;
mod context;
mod data;
pub mod debug_text;
mod drag_and_drop;
mod embedded_view;
pub(crate) mod grid;
pub mod gui_zoom;
mod highlight_state;
mod hit_test;
mod id;
mod id_salt;
mod input_state;
mod interaction;
pub mod introspection;
pub mod layers;
mod layout;
pub mod load;
mod memory;
pub mod os;
mod painter;
pub mod pass_state;
pub(crate) mod placer;
pub mod plugin;
pub mod response;
mod sense;
pub mod style;
pub mod text_selection;
#[cfg(feature = "experimental")]
pub mod theme;
#[cfg(not(feature = "experimental"))]
mod theme;
mod ui;
mod ui_builder;
mod ui_stack;
pub mod util;
pub mod viewport;
mod widget_rect;
pub mod widget_style;
pub mod widget_text;
pub mod widgets;

#[cfg(feature = "callstack")]
#[cfg(debug_assertions)]
mod callstack;
pub mod class;

pub use accesskit;
pub use accesskit::Role;

pub use epaint;
pub use epaint::ecolor;
pub use epaint::emath;

#[cfg(feature = "color-hex")]
pub use ecolor::hex_color;
pub use ecolor::{Color32, Rgba};
pub use emath::{
    Align, Align2, NumExt, Pos2, Rangef, Rect, RectAlign, Vec2, Vec2b, lerp, pos2, remap,
    remap_clamp, vec2,
};
pub use epaint::{
    ClippedPrimitive, ColorImage, CornerRadius, Direction, ImageData, Margin, Mesh, PaintCallback,
    PaintCallbackInfo, Shadow, Shape, Stroke, StrokeKind, TextureHandle, TextureId, mutex,
    text::{
        FallbackRequest, FontData, FontDefinitions, FontFamily, FontId, FontInsert, FontPriority,
        FontProvider, FontTweak, GlyphBitmap, GlyphRasterizer, GlyphRasterizerRequest,
        InsertFontFamily, MAX_GLYPH_SIZE, MissingGlyphPolicy, RasterizedGlyph,
        has_emoji_presentation,
    },
    textures::{TextureFilter, TextureOptions, TextureWrapMode, TexturesDelta},
};

pub mod text {
    pub use crate::text_selection::CCursorRange;
    pub use epaint::text::{
        ByteIndex, ByteRange, CharIndex, CharRange, FontData, FontDefinitions, FontFamily, Fonts,
        Galley, LayoutJob, LayoutSection, TextFormat, TextWrapping, cursor::CCursor,
    };
}

pub use self::{
    atomics::{
        AllocatedWidgetAtom, Atom, AtomClosure, AtomExt, AtomKind, AtomPaint, AtomPaintArgs, Atoms,
        ContainerAtom, CustomRects, IntoAtoms, IntoSizedArgs, IntoSizedResult, SizedAtom,
        SizedAtomKind, SizedContainerAtom, SizedWidgetAtom, WidgetAtom, WidgetAtomResponse,
    },
    containers::{
        Aligned, Area, AreaState, CentralPanel, ClosableTag, CollapsingHeader, CollapsingResponse,
        ComboBox, DragPanButtons, Frame, IconPainter, Modal, ModalResponse, Panel, PanelState,
        Popup, PopupAnchor, PopupCloseBehavior, PopupKind, Resize, Scene, ScrollArea,
        SetOpenCommand, Sides, Tooltip, Window, WindowDrag, collapsing_header, frame,
        menu::{self, MenuBar},
        modal, panel, scroll_area,
    },
    context::{Context, RepaintCause, RequestRepaintInfo, ViewportState},
    data::{
        Key, ScreenshotCallback,
        input::{
            DroppedFile, DroppedFileHandle, Event, EventFilter, HoveredFile, ImeEvent,
            KeyboardShortcut, ModifierNames, Modifiers, MouseWheelSource, MouseWheelUnit,
            NUM_POINTER_BUTTONS, PointerButton, RawInput, SafeAreaInsets, TouchDeviceId, TouchId,
            TouchPhase, ViewportEvent, ViewportInfo,
        },
        output::{
            self, CursorIcon, CustomCursorImage, FullOutput, LogicOutput, OpenUrl, OutputCommand,
            PlatformOutput, UserAttentionType, WidgetInfo, role_description,
        },
    },
    drag_and_drop::DragAndDrop,
    embedded_view::{EmbeddedView, EmbeddedViewOutput, EmbeddedViewPlacement},
    epaint::text::TextWrapMode,
    grid::Grid,
    highlight_state::HighlightState,
    hit_test::WidgetHits,
    id::{Id, IdMap, IdSet},
    id_salt::{AsIdSalt, IdSalt, IdSaltMap, IdSaltSet},
    input_state::{
        InputOptions, InputState, MultiTouchInfo, PointerState, ScrollAnchor, SurrenderFocusOn,
    },
    interaction::InteractionSnapshot,
    layers::{LayerId, Order},
    layout::Layout,
    load::SizeHint,
    memory::{Areas, FocusDirection, Memory, Options, Theme, ThemePreference},
    painter::Painter,
    plugin::Plugin,
    response::{InnerResponse, Response},
    sense::Sense,
    style::{
        CodeVisuals, DelayedHighlight, FadeOut, FontSelection, GridStyle, Spacing, Style,
        TableStyle, TextStyle, Visuals,
    },
    text::{Galley, TextFormat},
    ui::Ui,
    ui_builder::{IdSource, UiBuilder},
    ui_stack::{UiKind, UiStack, UiStackInfo, UiStackIterator, UiTags},
    viewport::{
        CursorGrab, DeferredViewportUiCallback, IMEPurpose, IconData, ImmediateViewport,
        ImmediateViewportRendererCallback, OrderedViewportIdMap, ResizeDirection, SystemTheme,
        ViewportBuilder, ViewportClass, ViewportCommand, ViewportId, ViewportIdMap, ViewportIdPair,
        ViewportIdSet, ViewportOutput, WindowLevel, X11WindowType,
    },
    widget_rect::{InteractOptions, WidgetRect, WidgetRects},
    widget_text::{RichText, WidgetText},
    widgets::{
        BoxedWidget, Button, Checkbox, CompletionOutput, CompletionPopup, CompletionQuery,
        DragValue, DragValueSettings, FrameDurations, Hyperlink, Image, ImageFit, ImageOptions,
        ImageSize, ImageSource, Label, Link, NumFormatter, NumParser, ProgressBar, RadioButton,
        RangeSlider, Separator, Slider, SliderClamping, SliderOrientation, SliderSpec, Spinner,
        Suggestion, TextBuffer, TextEdit, ValueFormat, Widget, WidgetWithState, color_picker,
        decode_animated_image_uri, global_theme_preference_buttons, has_gif_magic_header,
        has_webp_header, paint_texture_at, reset_button, reset_button_with, text_edit,
    },
};

#[expect(deprecated)]
pub use self::{
    atomics::{AllocatedAtomLayout, AtomLayout, AtomLayoutResponse, SizedAtomLayout},
    id::AsId,
    widgets::global_theme_preference_switch,
};

pub(crate) use self::{
    containers::{area, resize},
    layout::Region,
};

// ----------------------------------------------------------------------------

pub fn warn_if_debug_build(ui: &mut crate::Ui) {
    if cfg!(debug_assertions) {
        ui.label(
            RichText::new("⚠️ Debug build ⚠️")
                .small()
                .color(ui.visuals().warn_fg_color),
        )
        .on_hover_text("egui was compiled with debug assertions enabled.");
    }
}

// ----------------------------------------------------------------------------

#[macro_export]
macro_rules! include_image {
    ($path:expr $(,)?) => {
        $crate::ImageSource::Bytes {
            uri: ::std::borrow::Cow::Borrowed(concat!("bytes://", $path)),
            bytes: $crate::load::Bytes::Static(include_bytes!($path)),
        }
    };
}

#[macro_export]
macro_rules! github_link_file_line {
    ($github_url: expr, $label: expr) => {{
        let url = format!("{}{}#L{}", $github_url, file!(), line!());
        $crate::Hyperlink::from_label_and_url($label, url)
    }};
}

#[macro_export]
macro_rules! github_link_file {
    ($github_url: expr, $label: expr) => {{
        let url = format!("{}{}", $github_url, file!());
        $crate::Hyperlink::from_label_and_url($label, url)
    }};
}

// ----------------------------------------------------------------------------

pub(crate) const MINUS_CHAR_STR: &str = "−";

#[cfg(feature = "default_fonts")]
pub use epaint::special_emojis;

#[deprecated = "Renamed to `egui::Role` (a re-export of `accesskit::Role`). \
Note that some variants were renamed too, e.g. `WidgetType::TextEdit` is now `Role::TextInput`."]
pub type WidgetType = Role;

// ----------------------------------------------------------------------------

pub fn __run_test_ctx(mut run_ui: impl FnMut(&Context)) {
    let ctx = Context::default();
    ctx.set_fonts(FontDefinitions::empty()); // prevent fonts from being loaded (save CPU time)
    let output = ctx.run_pass(Default::default(), |ctx| {
        run_ui(ctx);
    });
    output.drop_without_applying_deltas();
}

pub fn __run_test_ui(mut add_contents: impl FnMut(&mut Ui)) {
    let ctx = Context::default();
    ctx.set_fonts(FontDefinitions::empty()); // prevent fonts from being loaded (save CPU time)
    let output = ctx.run_ui(Default::default(), |ui| {
        add_contents(ui);
    });
    output.drop_without_applying_deltas();
}

pub fn accesskit_root_id() -> Id {
    Id::unique("accesskit_root")
}
