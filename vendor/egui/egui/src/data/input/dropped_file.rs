use alloc::sync::Arc;
use std::path::Path;

#[cfg(target_arch = "wasm32")]
use core::pin::Pin;

pub trait DroppedFile: core::fmt::Debug {
    fn path(&self) -> &Path;

    #[cfg(target_arch = "wasm32")]
    fn bytes_async(&self) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, String>> + '_>>;

    #[cfg(not(target_arch = "wasm32"))]
    fn bytes(&self) -> Result<Vec<u8>, String>;

    #[cfg(all(target_arch = "wasm32", feature = "web_file"))]
    fn web_file(&self) -> Option<&web_sys::File> {
        None
    }
}

pub type DroppedFileHandle = Arc<dyn DroppedFile + Send + Sync>;
