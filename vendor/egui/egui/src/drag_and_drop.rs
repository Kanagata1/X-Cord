use alloc::sync::Arc;
use core::any::Any;

use crate::{Context, CursorIcon, Plugin, Ui};

#[doc(alias = "drag and drop")]
#[derive(Clone, Default)]
pub struct DragAndDrop {
    payload: Option<Arc<dyn Any + Send + Sync>>,
}

impl Plugin for DragAndDrop {
    fn debug_name(&self) -> &'static str {
        "DragAndDrop"
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        let has_any_payload = self.payload.is_some();

        if has_any_payload {
            let abort_dnd_due_to_escape_key =
                ui.input_mut(|i| i.consume_key(crate::Modifiers::NONE, crate::Key::Escape));

            if abort_dnd_due_to_escape_key {
                self.payload = None;
            }
        }
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let has_any_payload = self.payload.is_some();

        if has_any_payload {
            let abort_dnd_due_to_mouse_release = ui.input_mut(|i| i.pointer.any_released());

            if abort_dnd_due_to_mouse_release {
                self.payload = None;
            } else {
                // We set the cursor icon only if its default, as the user code might have
                // explicitly set it already.
                ui.output_mut(|o| {
                    if o.cursor_icon == CursorIcon::Default {
                        o.cursor_icon = CursorIcon::Grabbing;
                    }
                });
            }
        }
    }
}

impl DragAndDrop {
    pub fn set_payload<Payload>(ctx: &Context, payload: Payload)
    where
        Payload: Any + Send + Sync,
    {
        ctx.plugin::<Self>().lock().payload = Some(Arc::new(payload));
    }

    pub fn clear_payload(ctx: &Context) {
        ctx.plugin::<Self>().lock().payload = None;
    }

    pub fn payload<Payload>(ctx: &Context) -> Option<Arc<Payload>>
    where
        Payload: Any + Send + Sync,
    {
        Arc::clone(ctx.plugin::<Self>().lock().payload.as_ref()?)
            .downcast()
            .ok()
    }

    pub fn take_payload<Payload>(ctx: &Context) -> Option<Arc<Payload>>
    where
        Payload: Any + Send + Sync,
    {
        ctx.plugin::<Self>().lock().payload.take()?.downcast().ok()
    }

    pub fn has_payload_of_type<Payload>(ctx: &Context) -> bool
    where
        Payload: Any + Send + Sync,
    {
        Self::payload::<Payload>(ctx).is_some()
    }

    pub fn has_any_payload(ctx: &Context) -> bool {
        ctx.plugin::<Self>().lock().payload.is_some()
    }
}
