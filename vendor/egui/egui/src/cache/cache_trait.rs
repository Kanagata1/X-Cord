#[expect(clippy::len_without_is_empty)]
pub trait CacheTrait: 'static + Send + Sync + core::any::Any {
    fn update(&mut self);

    fn len(&self) -> usize;
}
