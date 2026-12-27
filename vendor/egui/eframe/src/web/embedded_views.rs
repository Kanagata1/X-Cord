
use egui::{Context, EmbeddedViewOutput, EmbeddedViewPlacement, Pos2, Rect, vec2};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::JsValue;
use web_sys::{HtmlCanvasElement, HtmlElement};

pub(crate) struct WebEmbeddedViews {
    canvas: HtmlCanvasElement,

    elements: Option<Elements>,

    current_input_style: Option<InputStyle>,

    views_below: Vec<egui::Id>,

    focused: Option<web_sys::Element>,
}

impl Drop for WebEmbeddedViews {
    fn drop(&mut self) {
        // The canvas outlives the runner, and another runner may be started on it.
        if self.current_input_style.is_some() {
            self.canvas.style().remove_property("pointer-events").ok();
        }
    }
}

#[derive(PartialEq)]
struct InputStyle {
    element: String,

    rects: Vec<Rect>,
}

const CONTAINER_ATTRIBUTE: &str = "data-egui-embedded-view-container";

struct Elements {
    container: HtmlElement,

    container_offset: (f64, f64),

    input: HtmlElement,

    input_rects: Vec<HtmlElement>,
}

impl Drop for Elements {
    fn drop(&mut self) {
        self.container.remove();
    }
}

impl WebEmbeddedViews {
    pub fn new(canvas: HtmlCanvasElement) -> Self {
        // Create the elements now, so that eframe can install its event listeners on the input element
        // at startup.
        let elements = Elements::new(&canvas)
            .inspect_err(|err| log::debug!("No embedded views below the canvas: {err:?}"))
            .ok();
        Self {
            canvas,
            elements,
            current_input_style: None,
            views_below: Vec::new(),
            focused: None,
        }
    }

    pub fn input_element(&self) -> Option<&HtmlElement> {
        self.elements.as_ref().map(|elements| &elements.input)
    }

    pub fn has_focus(&self) -> bool {
        let Some(elements) = &self.elements else {
            return false;
        };
        elements
            .container
            .owner_document()
            .and_then(|document| document.active_element())
            .is_some_and(|active| elements.container.contains(Some(&active)))
    }

    pub fn shows_views_below(&self) -> bool {
        self.current_input_style.is_some()
    }

    pub fn is_view_below(&self, id: egui::Id) -> bool {
        self.views_below.contains(&id)
    }

    pub fn lost_focus_with_its_view(&mut self) -> bool {
        let Some(elements) = &self.elements else {
            return false;
        };
        let active = elements
            .container
            .owner_document()
            .and_then(|document| document.active_element());
        let in_view = active
            .clone()
            .filter(|active| elements.container.contains(Some(active)));
        let previous = core::mem::replace(&mut self.focused, in_view);

        let is_nowhere = active.is_none_or(|active| active.tag_name() == "BODY");
        let went_away = previous.is_some_and(|element| {
            let rect = element.get_bounding_client_rect();
            !element.is_connected() || (rect.width() == 0.0 && rect.height() == 0.0)
        });
        is_nowhere && went_away
    }

    pub fn route_input(&mut self, ctx: &Context, outputs: &[EmbeddedViewOutput]) {
        let Self {
            canvas,
            elements: Some(elements),
            current_input_style,
            views_below,
            focused: _,
        } = self
        else {
            return;
        };
        // The browser delivers the pointer input to views above the canvas without help.
        let mut below = outputs
            .iter()
            .filter(|output| output.side == EmbeddedViewPlacement::Below)
            .peekable();
        views_below.clear();
        views_below.extend(
            outputs
                .iter()
                .filter(|output| output.side == EmbeddedViewPlacement::Below)
                .map(|output| output.id),
        );
        let input_style = below.peek().is_some().then(|| {
            // While egui has a pointer button down, the input element covers the views too, so that
            // egui keeps getting the drag. eframe tracks a drag with `mousemove` events on the
            // document, and the document gets none while the pointer is over an `<iframe>`.
            let egui_press = ctx.input(|input| input.pointer.any_down());
            let view_areas: Vec<Rect> = if egui_press {
                Vec::new()
            } else {
                let to_css = to_css_pixels(ctx, canvas);
                below
                    .flat_map(EmbeddedViewOutput::view_input_areas)
                    .map(to_css)
                    .collect()
            };
            input_style(canvas, &view_areas)
        });
        if input_style.is_some() {
            if current_input_style.is_none() {
                elements.position_like(canvas);
            }
            // Scrolling moves the canvas and the container together. Only a change of the
            // layout around the canvas moves one without the other.
            elements.anchor_to(canvas);
        }
        if input_style == *current_input_style {
            return;
        }
        let canvas_style = canvas.style();
        if let Some(style) = &input_style {
            canvas_style.set_property("pointer-events", "none").ok();
            // Only when the views come on screen, not on every change of the input element.
            if current_input_style.is_none()
                && computed_position(canvas).as_deref() == Some("static")
            {
                canvas_style.set_property("position", "relative").ok();
            }
            set_style(&elements.input, &style.element);
            if let Err(err) = elements.set_input_rects(&style.rects) {
                log::warn!(
                    "Failed to lay out the input element: {}",
                    super::string_from_js_value(&err)
                );
            }
        } else {
            canvas_style.remove_property("pointer-events").ok();
            set_style(&elements.input, "display: none;");
        }
        *current_input_style = input_style;
    }
}

pub(crate) fn container_of(canvas: &HtmlCanvasElement) -> Result<HtmlElement, JsValue> {
    let mut sibling = canvas.previous_element_sibling();
    loop {
        let Some(element) = sibling else {
            return Err(JsValue::from_str(
                "eframe has no element for embedded views next to its canvas. Add the canvas to \
                 the document before starting eframe, and keep it under the same parent element.",
            ));
        };
        if element.has_attribute(CONTAINER_ATTRIBUTE) {
            return Ok(element.unchecked_into::<HtmlElement>());
        }
        sibling = element.previous_element_sibling();
    }
}

fn computed_position(canvas: &HtmlCanvasElement) -> Option<String> {
    web_sys::window()?
        .get_computed_style(canvas)
        .ok()??
        .get_property_value("position")
        .ok()
}

fn to_css_pixels(
    ctx: &Context,
    canvas: &HtmlCanvasElement,
) -> impl Fn(Rect) -> Rect + Copy + use<> {
    let zoom = ctx.zoom_factor();
    let css_width = canvas.get_bounding_client_rect().width() as f32;
    let lag = css_width / (ctx.viewport_rect().width() * zoom);
    let scale = if lag.is_finite() && 0.0 < lag {
        zoom * lag
    } else {
        zoom
    };
    move |rect| rect * scale
}

fn input_style(canvas: &HtmlCanvasElement, view_areas: &[Rect]) -> InputStyle {
    let rect = canvas.get_bounding_client_rect();
    // The container's top left corner is the canvas's. The maximum `z-index` puts the input
    // element in front of the views. It takes no pointer input itself, only its rects do.
    let element = format!(
        "position: absolute; left: 0px; top: 0px; width: {}px; height: {}px; \
         z-index: 2147483647; pointer-events: none; user-select: none;",
        rect.width(),
        rect.height(),
    );
    let canvas_rect =
        Rect::from_min_size(Pos2::ZERO, vec2(rect.width() as f32, rect.height() as f32));
    InputStyle {
        element,
        rects: canvas_rect.subtract(view_areas),
    }
}

impl Elements {
    fn new(canvas: &HtmlCanvasElement) -> Result<Self, JsValue> {
        let document = canvas
            .owner_document()
            .ok_or_else(|| JsValue::from_str("The canvas has no document"))?;
        let parent = canvas
            .parent_node()
            .ok_or_else(|| JsValue::from_str("The canvas isn't in the document"))?;

        let container: HtmlElement = document.create_element("div")?.unchecked_into();
        container.set_attribute(CONTAINER_ATTRIBUTE, "")?;
        // The `z-index` makes the container a stacking context, so the `z-index` of the views
        // and the input element only orders them within it. Its children inherit
        // `pointer-events: none`, so the input element and the views have to set
        // `pointer-events: auto`.
        set_style(
            &container,
            "position: absolute; left: 0px; top: 0px; width: 0; height: 0; z-index: 0; \
             pointer-events: none;",
        );
        let input: HtmlElement = document.create_element("div")?.unchecked_into();
        set_style(&input, "display: none;");
        container.append_child(&input)?;
        parent.insert_before(&container, Some(canvas))?;

        Ok(Self {
            container,
            container_offset: (0.0, 0.0),
            input,
            input_rects: Vec::new(),
        })
    }

    fn anchor_to(&mut self, canvas: &HtmlCanvasElement) {
        let canvas = canvas.get_bounding_client_rect();
        let container = self.container.get_bounding_client_rect();
        let (dx, dy) = (
            canvas.left() - container.left(),
            canvas.top() - container.top(),
        );
        if dx.abs() < 0.01 && dy.abs() < 0.01 {
            return;
        }
        self.container_offset.0 += dx;
        self.container_offset.1 += dy;
        let style = self.container.style();
        style
            .set_property("left", &format!("{}px", self.container_offset.0))
            .ok();
        style
            .set_property("top", &format!("{}px", self.container_offset.1))
            .ok();
    }

    fn position_like(&self, canvas: &HtmlCanvasElement) {
        let position = if computed_position(canvas).as_deref() == Some("fixed") {
            "fixed"
        } else {
            "absolute"
        };
        self.container
            .style()
            .set_property("position", position)
            .ok();
    }

    fn set_input_rects(&mut self, rects: &[Rect]) -> Result<(), JsValue> {
        while self.input_rects.len() < rects.len() {
            let document = self
                .input
                .owner_document()
                .ok_or_else(|| JsValue::from_str("The input element has no document"))?;
            let element: HtmlElement = document.create_element("div")?.unchecked_into();
            self.input.append_child(&element)?;
            self.input_rects.push(element);
        }
        for (i, element) in self.input_rects.iter().enumerate() {
            if let Some(rect) = rects.get(i) {
                set_style(
                    element,
                    &format!(
                        "position: absolute; left: {}px; top: {}px; width: {}px; height: {}px; \
                         pointer-events: auto;",
                        rect.min.x,
                        rect.min.y,
                        rect.width(),
                        rect.height(),
                    ),
                );
            } else {
                set_style(element, "display: none;");
            }
        }
        Ok(())
    }
}

fn set_style(element: &web_sys::Element, css: &str) {
    element.set_attribute("style", css).ok();
}
