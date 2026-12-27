
use crate::{Response, Ui};

pub type BoxedWidget<'a> = Box<dyn FnOnce(&mut Ui) -> Response + 'a>;

mod button;
mod checkbox;
pub mod color_picker;
pub(crate) mod drag_value;
mod hyperlink;
mod image;
mod label;
mod progress_bar;
mod radio_button;
mod range_slider;
mod separator;
mod slider;
mod slider_core;
pub(crate) use slider_core::accesskit_set_value_request;
mod spinner;
pub mod text_edit;
mod value_format;

pub use self::{
    button::Button,
    checkbox::Checkbox,
    drag_value::DragValue,
    hyperlink::{Hyperlink, Link},
    image::{
        FrameDurations, Image, ImageFit, ImageOptions, ImageSize, ImageSource,
        decode_animated_image_uri, has_gif_magic_header, has_webp_header, paint_texture_at,
    },
    label::Label,
    progress_bar::ProgressBar,
    radio_button::RadioButton,
    range_slider::RangeSlider,
    separator::Separator,
    slider::{Slider, SliderClamping, SliderOrientation},
    slider_core::{DragValueSettings, SliderSpec},
    spinner::Spinner,
    text_edit::{
        CompletionOutput, CompletionPopup, CompletionQuery, Suggestion, TextBuffer, TextEdit,
    },
    value_format::{NumFormatter, NumParser, ValueFormat},
};

// ----------------------------------------------------------------------------

#[must_use = "You should put this widget in a ui with `ui.add(widget);`"]
pub trait Widget {
    fn ui(self, ui: &mut Ui) -> Response;

    #[inline]
    fn boxed<'a>(self) -> BoxedWidget<'a>
    where
        Self: Sized + 'a,
    {
        Box::new(move |ui: &mut Ui| ui.add(self))
    }
}

#[test]
fn widgets_can_be_boxed() {
    let _: BoxedWidget<'static> = Button::new("boxed").boxed();
}

impl<F> Widget for F
where
    F: FnOnce(&mut Ui) -> Response,
{
    fn ui(self, ui: &mut Ui) -> Response {
        self(ui)
    }
}

pub trait WidgetWithState {
    type State;
}

// ----------------------------------------------------------------------------

pub fn reset_button<T: Default + PartialEq>(ui: &mut Ui, value: &mut T, text: &str) {
    reset_button_with(ui, value, text, T::default());
}

pub fn reset_button_with<T: PartialEq>(ui: &mut Ui, value: &mut T, text: &str, reset_value: T) {
    if ui
        .add_enabled(*value != reset_value, Button::new(text))
        .clicked()
    {
        *value = reset_value;
    }
}

// ----------------------------------------------------------------------------

#[deprecated = "Use `global_theme_preference_buttons` instead: it also covers following the system theme"]
pub fn global_theme_preference_switch(ui: &mut Ui) {
    if let Some(new_theme) = ui.ctx().theme().small_toggle_button(ui) {
        ui.ctx().set_theme(new_theme);
    }
}

pub fn global_theme_preference_buttons(ui: &mut Ui) {
    let mut theme_preference = ui.options(|opt| opt.theme_preference);
    theme_preference.buttons(ui);
    ui.ctx().set_theme(theme_preference);
}
