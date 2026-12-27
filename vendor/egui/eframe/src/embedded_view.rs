
#[derive(Clone)]
pub struct EmbeddedViews {
    #[cfg(not(target_arch = "wasm32"))]
    raw_window_handle: Result<raw_window_handle::RawWindowHandle, raw_window_handle::HandleError>,

    #[cfg(target_arch = "wasm32")]
    canvas: Option<web_sys::HtmlCanvasElement>,
}

impl core::fmt::Debug for EmbeddedViews {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("EmbeddedViews").finish_non_exhaustive()
    }
}

impl EmbeddedViews {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn new(
        raw_window_handle: Result<
            raw_window_handle::RawWindowHandle,
            raw_window_handle::HandleError,
        >,
    ) -> Self {
        Self { raw_window_handle }
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn new(canvas: web_sys::HtmlCanvasElement) -> Self {
        Self {
            canvas: Some(canvas),
        }
    }

    pub(crate) fn detached() -> Self {
        cfg_select! {
            target_arch = "wasm32" => Self { canvas: None },
            _ => Self::new(Err(raw_window_handle::HandleError::NotSupported)),
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn canvas(&self) -> Option<&web_sys::HtmlCanvasElement> {
        self.canvas.as_ref()
    }

    #[cfg(target_arch = "wasm32")]
    pub fn container(&self) -> Result<web_sys::HtmlElement, wasm_bindgen::JsValue> {
        let canvas = self.canvas().ok_or_else(|| {
            wasm_bindgen::JsValue::from_str("These embedded views aren't attached to a canvas")
        })?;
        crate::web::embedded_views::container_of(canvas)
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[expect(unsafe_code)]
impl raw_window_handle::HasWindowHandle for EmbeddedViews {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        // SAFETY: eframe keeps the root window alive until after it has dropped the app, which
        // holds any clones of `self`.
        unsafe {
            Ok(raw_window_handle::WindowHandle::borrow_raw(
                self.raw_window_handle.clone()?,
            ))
        }
    }
}
