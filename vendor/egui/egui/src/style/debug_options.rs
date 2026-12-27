
use crate::widgets::{DragValue, reset_button};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct DebugOptions {
    #[cfg(debug_assertions)]
    pub debug_on_hover: bool,

    #[cfg(debug_assertions)]
    pub debug_on_hover_with_all_modifiers: bool,

    #[cfg(debug_assertions)]
    pub hover_shows_next: bool,

    pub show_expand_width: bool,

    pub show_expand_height: bool,

    pub show_resize: bool,

    pub show_interactive_widgets: bool,

    pub show_widget_hits: bool,

    pub warn_if_rect_changes_id: bool,

    pub consecutive_multipass_warning_cutoff: Option<usize>,

    pub show_unaligned: bool,

    pub show_focused_widget: bool,
}

impl Default for DebugOptions {
    fn default() -> Self {
        Self {
            debug_on_hover: false,
            debug_on_hover_with_all_modifiers: cfg!(feature = "callstack")
                && !cfg!(target_arch = "wasm32"),
            hover_shows_next: false,
            show_expand_width: false,
            show_expand_height: false,
            show_resize: false,
            show_interactive_widgets: false,
            show_widget_hits: false,
            warn_if_rect_changes_id: false,
            consecutive_multipass_warning_cutoff: Some(3),
            show_unaligned: cfg!(debug_assertions),
            show_focused_widget: false,
        }
    }
}

impl DebugOptions {
    pub fn ui(&mut self, ui: &mut crate::Ui) {
        let Self {
            debug_on_hover,
            debug_on_hover_with_all_modifiers,
            hover_shows_next,
            show_expand_width,
            show_expand_height,
            show_resize,
            show_interactive_widgets,
            show_widget_hits,
            warn_if_rect_changes_id,
            consecutive_multipass_warning_cutoff,
            show_unaligned,
            show_focused_widget,
        } = self;

        {
            ui.checkbox(debug_on_hover, "Show widget info on hover.");
            ui.checkbox(
                debug_on_hover_with_all_modifiers,
                "Show widget info on hover if holding all modifier keys",
            );

            ui.checkbox(hover_shows_next, "Show next widget placement on hover");
        }

        ui.checkbox(
            show_expand_width,
            "Show which widgets make their parent wider",
        );
        ui.checkbox(
            show_expand_height,
            "Show which widgets make their parent higher",
        );
        ui.checkbox(show_resize, "Debug Resize");

        ui.checkbox(
            show_interactive_widgets,
            "Show an overlay on all interactive widgets",
        );

        ui.checkbox(show_widget_hits, "Show widgets under mouse pointer");

        ui.checkbox(
            warn_if_rect_changes_id,
            "Warn if a Rect changes Id between frames",
        );

        ui.horizontal(|ui| {
            let mut warn = consecutive_multipass_warning_cutoff.is_some();
            ui.checkbox(
                &mut warn,
                "Warn if request_discard is called many frames in a row",
            );
            if warn {
                let cutoff = consecutive_multipass_warning_cutoff.get_or_insert(3);
                ui.add(
                    DragValue::new(cutoff)
                        .range(1..=usize::MAX)
                        .suffix(" frames"),
                );
            } else {
                *consecutive_multipass_warning_cutoff = None;
            }
        });

        ui.checkbox(
            show_unaligned,
            "Show rectangles not aligned to integer point coordinates",
        );

        ui.checkbox(
            show_focused_widget,
            "Highlight which widget has keyboard focus",
        );

        ui.vertical_centered(|ui| reset_button(ui, self, "Reset debug options"));
    }
}
