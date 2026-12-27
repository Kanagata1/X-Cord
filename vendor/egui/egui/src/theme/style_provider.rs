use core::any::TypeId;

use crate::widget_style::StyleArgs;

#[cfg_attr(
    not(feature = "experimental"),
    expect(
        unnameable_types,
        reason = "Only nameable with the `experimental` feature"
    )
)]
pub trait StyleProvider<S> {
    fn style(&mut self, modifiers: &StyleArgs<'_>) -> S;

    fn type_id(&self) -> TypeId
    where
        Self: 'static,
    {
        TypeId::of::<Self>()
    }
}
