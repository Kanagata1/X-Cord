use egui::ScreenshotCallback;
use wasm_bindgen::JsValue;

pub(crate) trait WebPainter {
    // Create a new web painter targeting a given canvas.
    // fn new(canvas: HtmlCanvasElement, options: &WebOptions) -> Result<Self, String>
    // where
    //     Self: Sized;

    fn canvas(&self) -> &web_sys::HtmlCanvasElement;

    fn max_texture_side(&self) -> usize;

    fn paint_and_update_textures(
        &mut self,
        clear_color: [f32; 4],
        clipped_primitives: &[egui::ClippedPrimitive],
        pixels_per_point: f32,
        textures_delta: &mut egui::TexturesDelta,
        capture: Vec<ScreenshotCallback>,
    ) -> Result<(), JsValue>;

    fn set_transparent(&mut self, _transparent: bool) {}

    fn destroy(&mut self);
}
