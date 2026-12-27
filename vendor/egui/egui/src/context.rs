#![allow(missing_docs)]

use alloc::{borrow::Cow, sync::Arc};
use core::{cell::RefCell, panic::Location, time::Duration};

use emath::GuiRounding as _;
use epaint::{
    ClippedPrimitive, ClippedShape, Color32, ImageData, Pos2, Rect, StrokeKind,
    TessellationOptions, TextureId, Vec2,
    emath::TSTransform,
    mutex::RwLock,
    stats::PaintStats,
    tessellator,
    text::{FontInsert, FontPriority, Fonts, FontsView, TextOptions, ViewportKey},
    vec2,
};

use crate::{
    Align2, CursorIcon, DeferredViewportUiCallback, FontDefinitions, FontProvider, GlyphRasterizer,
    Grid, Id, ImmediateViewport, ImmediateViewportRendererCallback, Key, KeyboardShortcut, Label,
    LayerId, Memory, MissingGlyphPolicy, ModifierNames, Modifiers, NumExt as _, Order, Painter,
    RawInput, Response, RichText, SafeAreaInsets, ScrollArea, Sense, Style, TextStyle,
    TextureHandle, TextureOptions, Ui, UiBuilder, ViewportBuilder, ViewportCommand, ViewportId,
    ViewportIdMap, ViewportIdPair, ViewportIdSet, ViewportOutput, Visuals, Widget as _, WidgetRect,
    WidgetText,
    animation_manager::AnimationManager,
    containers::{self, area::AreaState},
    data::output::PlatformOutput,
    hit_test::WidgetHits,
    input_state::{InputState, MultiTouchInfo, PointerEvent, SurrenderFocusOn},
    interaction::InteractionSnapshot,
    layers::GraphicLayers,
    load::{self, Bytes, Loaders, SizedTexture},
    memory::{Options, Theme},
    os::OperatingSystem,
    output::{FullOutput, LogicOutput},
    pass_state::PassState,
    plugin::{self, TypedPluginHandle},
    resize, response, scroll_area, theme,
    util::IdTypeMap,
    viewport::ViewportClass,
    widget_style::{StyleArgs, WidgetStyle},
};

use crate::IdMap;

#[derive(Clone, Copy, Debug)]
pub struct RequestRepaintInfo {
    pub viewport_id: ViewportId,

    pub delay: Duration,

    pub current_cumulative_pass_nr: u64,
}

// ----------------------------------------------------------------------------

thread_local! {
    static IMMEDIATE_VIEWPORT_RENDERER: RefCell<Option<Box<ImmediateViewportRendererCallback>>> = Default::default();
}

// ----------------------------------------------------------------------------

struct WrappedTextureManager(Arc<RwLock<epaint::TextureManager>>);

impl Default for WrappedTextureManager {
    fn default() -> Self {
        let mut tex_mngr = epaint::textures::TextureManager::default();

        // Will be filled in later
        let font_id = tex_mngr.alloc(
            "egui_font_texture".into(),
            epaint::ColorImage::filled([0, 0], Color32::TRANSPARENT).into(),
            Default::default(),
        );
        assert_eq!(
            font_id,
            TextureId::default(),
            "font id should be equal to TextureId::default(), but was {font_id:?}",
        );

        Self(Arc::new(RwLock::new(tex_mngr)))
    }
}

// ----------------------------------------------------------------------------

impl ContextImpl {
    fn begin_pass_repaint_logic(&mut self, viewport_id: ViewportId) {
        let viewport = self.viewports.entry(viewport_id).or_default();

        core::mem::swap(
            &mut viewport.repaint.prev_causes,
            &mut viewport.repaint.causes,
        );
        viewport.repaint.causes.clear();

        viewport.repaint.prev_pass_paint_delay = viewport.repaint.repaint_delay;

        if viewport.repaint.outstanding == 0 {
            // We are repainting now, so we can wait a while for the next repaint.
            viewport.repaint.repaint_delay = Duration::MAX;
        } else {
            viewport.repaint.repaint_delay = Duration::ZERO;
            viewport.repaint.outstanding -= 1;
            if let Some(callback) = &self.request_repaint_callback {
                (callback)(RequestRepaintInfo {
                    viewport_id,
                    delay: Duration::ZERO,
                    current_cumulative_pass_nr: viewport.repaint.cumulative_pass_nr,
                });
            }
        }
    }

    fn request_repaint(&mut self, viewport_id: ViewportId, cause: RepaintCause) {
        self.request_repaint_after(Duration::ZERO, viewport_id, cause);
    }

    fn request_repaint_after(
        &mut self,
        delay: Duration,
        viewport_id: ViewportId,
        cause: RepaintCause,
    ) {
        let viewport = self.viewports.entry(viewport_id).or_default();

        if delay == Duration::ZERO {
            // Each request results in two repaints, just to give some things time to settle.
            // This solves some corner-cases of missing repaints on frame-delayed responses.
            viewport.repaint.outstanding = 1;
        } else {
            // For non-zero delays, we only repaint once, because
            // otherwise we would just schedule an immediate repaint _now_,
            // which would then clear the delay and repaint again.
            // Hovering a tooltip is a good example of a case where we want to repaint after a delay.
        }

        viewport.repaint.causes.push(cause);

        let info = RequestRepaintInfo {
            viewport_id,
            delay,
            current_cumulative_pass_nr: viewport.repaint.cumulative_pass_nr,
        };

        if let Some(observer) = &self.repaint_observer {
            (observer)(info);
        }

        // We save some CPU time by only calling the callback if we need to.
        // If the new delay is greater or equal to the previous lowest,
        // it means we have already called the callback, and don't need to do it again.
        if delay < viewport.repaint.repaint_delay {
            viewport.repaint.repaint_delay = delay;

            if let Some(callback) = &self.request_repaint_callback {
                (callback)(info);
            }
        }
    }

    #[must_use]
    fn requested_immediate_repaint_prev_pass(&self, viewport_id: &ViewportId) -> bool {
        self.viewports
            .get(viewport_id)
            .is_some_and(|v| v.repaint.requested_immediate_repaint_prev_pass())
    }

    #[must_use]
    fn has_requested_repaint(&self, viewport_id: &ViewportId) -> bool {
        self.viewports
            .get(viewport_id)
            .is_some_and(|v| 0 < v.repaint.outstanding || v.repaint.repaint_delay < Duration::MAX)
    }
}

// ----------------------------------------------------------------------------

#[derive(Default)]
#[expect(clippy::large_enum_variant, reason = "There is only one per viewport")]
enum RootUi {
    #[default]
    Pending,

    Available(Ui),

    Borrowed,
}

#[derive(Default)]
pub struct ViewportState {
    pub class: ViewportClass,

    pub builder: ViewportBuilder,

    pub viewport_ui_cb: Option<Arc<DeferredViewportUiCallback>>,

    pub input: InputState,

    pub this_pass: PassState,

    pub prev_pass: PassState,

    pub used: bool,

    repaint: ViewportRepaintInfo,

    // ----------------------
    // Updated at the start of the pass:
    //
    pub hits: WidgetHits,

    pub interact_widgets: InteractionSnapshot,

    // ----------------------
    // The output of a pass:
    //
    pub graphics: GraphicLayers,

    pub output: PlatformOutput,

    pub commands: Vec<ViewportCommand>,

    // ----------------------
    // Cross-frame statistics:
    pub num_multipass_in_row: usize,

    pub(crate) last_sent_window_theme: Option<crate::SystemTheme>,

    root_ui: RootUi,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct RepaintCause {
    pub file: &'static str,

    pub line: u32,

    pub reason: Cow<'static, str>,
}

impl core::fmt::Debug for RepaintCause {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}:{} {}", self.file, self.line, self.reason)
    }
}

impl core::fmt::Display for RepaintCause {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}:{} {}", self.file, self.line, self.reason)
    }
}

impl RepaintCause {
    #[expect(clippy::new_without_default)]
    #[track_caller]
    pub fn new() -> Self {
        let caller = Location::caller();
        Self {
            file: caller.file(),
            line: caller.line(),
            reason: "".into(),
        }
    }

    #[track_caller]
    pub fn new_reason(reason: impl Into<Cow<'static, str>>) -> Self {
        let caller = Location::caller();
        Self {
            file: caller.file(),
            line: caller.line(),
            reason: reason.into(),
        }
    }
}

struct ViewportRepaintInfo {
    cumulative_frame_nr: u64,

    cumulative_pass_nr: u64,

    repaint_delay: Duration,

    outstanding: u8,

    causes: Vec<RepaintCause>,

    prev_causes: Vec<RepaintCause>,

    prev_pass_paint_delay: Duration,
}

impl Default for ViewportRepaintInfo {
    fn default() -> Self {
        Self {
            cumulative_frame_nr: 0,
            cumulative_pass_nr: 0,

            // We haven't scheduled a repaint yet.
            repaint_delay: Duration::MAX,

            // Let's run a couple of frames at the start, because why not.
            outstanding: 1,

            causes: Default::default(),
            prev_causes: Default::default(),

            prev_pass_paint_delay: Duration::MAX,
        }
    }
}

impl ViewportRepaintInfo {
    pub fn requested_immediate_repaint_prev_pass(&self) -> bool {
        self.prev_pass_paint_delay == Duration::ZERO
    }
}

// ----------------------------------------------------------------------------

#[derive(Default)]
struct ContextImpl {
    fonts: Option<Fonts>,
    font_definitions: FontDefinitions,
    glyph_rasterizers: Vec<GlyphRasterizer>,
    font_providers: Vec<Arc<dyn FontProvider>>,
    missing_glyph_policy: MissingGlyphPolicy,

    reload_fonts: bool,

    memory: Memory,
    animation_manager: AnimationManager,

    plugins: plugin::Plugins,
    called_on_exit: bool,
    safe_area: SafeAreaInsets,

    tex_manager: WrappedTextureManager,

    new_zoom_factor: Option<f32>,

    os: OperatingSystem,

    viewport_stack: Vec<ViewportIdPair>,

    last_viewport: ViewportId,

    paint_stats: PaintStats,

    request_repaint_callback: Option<Box<dyn Fn(RequestRepaintInfo) + Send + Sync>>,
    repaint_observer: Option<Box<dyn Fn(RequestRepaintInfo) + Send + Sync>>,

    viewport_parents: ViewportIdMap<ViewportId>,
    viewports: ViewportIdMap<ViewportState>,

    embed_viewports: bool,

    is_accesskit_enabled: bool,

    loaders: Arc<Loaders>,

    themes: theme::Themes,
}

impl ContextImpl {
    fn begin_pass(&mut self, mut new_raw_input: RawInput) {
        let viewport_id = new_raw_input.viewport_id;
        let parent_id = new_raw_input
            .viewports
            .get(&viewport_id)
            .and_then(|v| v.parent)
            .unwrap_or_default();
        let ids = ViewportIdPair::from_self_and_parent(viewport_id, parent_id);

        if let Some(safe_area) = new_raw_input.safe_area_insets {
            self.safe_area = safe_area;
        }

        let is_outermost_viewport = self.viewport_stack.is_empty(); // not necessarily root, just outermost immediate viewport
        self.viewport_stack.push(ids);

        self.begin_pass_repaint_logic(viewport_id);

        let viewport = self.viewports.entry(viewport_id).or_default();

        if is_outermost_viewport && let Some(new_zoom_factor) = self.new_zoom_factor.take() {
            let ratio = self.memory.options.zoom_factor / new_zoom_factor;
            self.memory.options.zoom_factor = new_zoom_factor;

            // This is a bit hacky, but is required to avoid jitter.
            // Before the first pass the previous input is only a placeholder,
            // so scale the rect the backend measured at the old zoom factor instead.
            let first_pass = viewport.repaint.cumulative_pass_nr == 0;
            let mut rect = match new_raw_input.screen_rect {
                Some(screen_rect) if first_pass => screen_rect,
                _ => viewport.input.content_rect(),
            };
            rect.min = (ratio * rect.min.to_vec2()).to_pos2();
            rect.max = (ratio * rect.max.to_vec2()).to_pos2();
            new_raw_input.screen_rect = Some(rect);
            // We should really scale everything else in the input too,
            // but the `screen_rect` is the most important part.
        }
        let native_pixels_per_point = new_raw_input
            .viewport()
            .native_pixels_per_point
            .unwrap_or(1.0);
        let pixels_per_point = self.memory.options.zoom_factor * native_pixels_per_point;

        let all_viewport_ids: ViewportIdSet = self.all_viewport_ids();

        let viewport = self.viewports.entry(self.viewport_id()).or_default();

        self.memory.begin_pass(&new_raw_input, &all_viewport_ids);

        if self.os == OperatingSystem::Mac
            && self
                .memory
                .options
                .input_options
                .ctrl_click_is_secondary_on_mac
        {
            viewport
                .input
                .pointer
                .ctrl_click_to_secondary(&mut new_raw_input.events);
        }

        viewport.input = core::mem::take(&mut viewport.input).begin_pass(
            new_raw_input,
            viewport.repaint.requested_immediate_repaint_prev_pass(),
            pixels_per_point,
            self.memory.options.input_options,
        );
        let repaint_after = viewport.input.wants_repaint_after();

        let content_rect = viewport.input.content_rect();

        viewport.this_pass.begin_pass();

        {
            // Areas that are not interactable are click-through: skip them in the hit-test.
            let mut layers: Vec<LayerId> = viewport
                .prev_pass
                .widgets
                .layer_ids()
                .filter(|layer_id| self.memory.areas().is_interactable(*layer_id))
                .collect();
            layers.sort_by(|&a, &b| self.memory.areas().compare_order(a, b));

            viewport.hits = if let Some(pos) = viewport.input.pointer.interact_pos() {
                let interact_radius = self.memory.options.style().interaction.interact_radius;

                crate::hit_test::hit_test(
                    &viewport.prev_pass.widgets,
                    &layers,
                    &self.memory.to_global,
                    pos,
                    interact_radius,
                )
            } else {
                WidgetHits::default()
            };

            viewport.interact_widgets = crate::interaction::interact(
                &viewport.interact_widgets,
                &viewport.prev_pass.widgets,
                &viewport.hits,
                &viewport.input,
                self.memory.interaction_mut(),
            );
        }

        // Ensure we register the background area so panels and background ui can catch clicks:
        self.memory.areas_mut().set_state(
            LayerId::background(),
            AreaState {
                pivot_pos: Some(content_rect.left_top()),
                pivot: Align2::LEFT_TOP,
                size: Some(content_rect.size()),
                interactable: true,
                last_became_visible_at: None,
            },
        );

        if self.is_accesskit_enabled {
            profiling::scope!("accesskit");
            use crate::pass_state::AccessKitPassState;
            let id = crate::accesskit_root_id();
            let mut root_node = accesskit::Node::new(accesskit::Role::Window);
            let pixels_per_point = viewport.input.pixels_per_point();
            root_node.set_transform(accesskit::Affine::scale(pixels_per_point.into()));
            // Screen readers name the window after this label.
            // On Linux (AT-SPI) nothing else names it.
            if let Some(title) = &viewport.input.viewport().title {
                root_node.set_label(title.as_str());
            }
            let mut nodes = IdMap::default();
            nodes.insert(id, root_node);
            viewport.this_pass.accesskit_state = Some(AccessKitPassState {
                nodes,
                parent_map: IdMap::default(),
                focus_fallback: None,
            });
        }

        self.update_fonts_mut();

        if let Some(delay) = repaint_after {
            self.request_repaint_after(delay, viewport_id, RepaintCause::new());
        }
    }

    fn update_fonts_mut(&mut self) {
        profiling::function_scope!();
        self.apply_font_changes();
        let text_options = self.text_options();
        let viewport_id = self.viewport_id();
        let fonts = self.fonts_or_create();
        {
            profiling::scope!("Fonts::begin_pass");
            fonts.begin_pass(text_options, ViewportKey::new(viewport_id.0.value()));
        }
    }

    fn fonts_or_create(&mut self) -> &mut Fonts {
        if self.fonts.is_none() {
            self.apply_font_changes();
        }
        let text_options = self.text_options();
        self.fonts.get_or_insert_with(|| {
            log::trace!("Creating new Fonts");
            profiling::scope!("Fonts::new");
            let mut fonts = Fonts::new(text_options, self.font_definitions.clone())
                .with_font_providers(self.font_providers.clone())
                .with_missing_glyph_policy(self.missing_glyph_policy);
            fonts.set_glyph_rasterizers(self.glyph_rasterizers.clone());
            fonts
        })
    }

    fn text_options(&mut self) -> TextOptions {
        let max_texture_side = self.viewport().input.max_texture_side;
        let Visuals {
            mut text_options, ..
        } = self.memory.options.style().visuals;
        text_options.max_texture_side = max_texture_side;
        text_options
    }

    fn apply_font_changes(&mut self) {
        if core::mem::take(&mut self.reload_fonts) {
            // The rasterizers or providers changed during the last pass.
            self.fonts = None;
        }

        if let Some(font_definitions) = self.memory.new_font_definitions.take() {
            // New font definition loaded, so we need to reload all fonts.
            self.fonts = None;
            self.font_definitions = font_definitions;

            log::trace!("Loading new font definitions");
        }

        if !self.memory.add_fonts.is_empty() {
            let fonts = self.memory.add_fonts.drain(..);
            for font in fonts {
                self.fonts = None; // recreate all the fonts
                for family in font.families {
                    let fam = self
                        .font_definitions
                        .families
                        .entry(family.family)
                        .or_default();
                    match family.priority {
                        FontPriority::Highest => fam.insert(0, font.name.clone()),
                        FontPriority::Lowest => fam.push(font.name.clone()),
                    }
                }
                self.font_definitions
                    .font_data
                    .insert(font.name, Arc::new(font.data));
            }

            log::trace!("Adding new fonts");
        }
    }

    fn accesskit_node_builder(&mut self, id: Id) -> Option<&mut accesskit::Node> {
        let this_pass = &mut self.viewport().this_pass;
        let state = this_pass.accesskit_state.as_mut()?;

        if !is_accesskit_visible(&this_pass.widgets, &state.parent_map, id) {
            return None;
        }

        let builders = &mut state.nodes;

        if let std::collections::hash_map::Entry::Vacant(entry) = builders.entry(id) {
            entry.insert(Default::default());

            fn find_accesskit_parent(
                parent_map: &IdMap<Id>,
                node_map: &IdMap<accesskit::Node>,
                id: Id,
            ) -> Option<Id> {
                if let Some(parent_id) = parent_map.get(&id) {
                    if node_map.contains_key(parent_id) {
                        Some(*parent_id)
                    } else {
                        find_accesskit_parent(parent_map, node_map, *parent_id)
                    }
                } else {
                    None
                }
            }

            let parent_id = find_accesskit_parent(&state.parent_map, builders, id)
                .unwrap_or_else(crate::accesskit_root_id);

            let parent_builder = builders.get_mut(&parent_id)?;
            parent_builder.push_child(id.accesskit_id());
        }

        builders.get_mut(&id)
    }

    fn pixels_per_point(&mut self) -> f32 {
        self.viewport().input.pixels_per_point
    }

    pub(crate) fn viewport_id(&self) -> ViewportId {
        self.viewport_stack.last().copied().unwrap_or_default().this
    }

    pub(crate) fn parent_viewport_id(&self) -> ViewportId {
        let viewport_id = self.viewport_id();
        *self
            .viewport_parents
            .get(&viewport_id)
            .unwrap_or(&ViewportId::ROOT)
    }

    fn all_viewport_ids(&self) -> ViewportIdSet {
        core::iter::chain(self.viewports.keys().copied(), [ViewportId::ROOT]).collect()
    }

    pub(crate) fn viewport(&mut self) -> &mut ViewportState {
        self.viewports.entry(self.viewport_id()).or_default()
    }

    fn viewport_for(&mut self, viewport_id: ViewportId) -> &mut ViewportState {
        self.viewports.entry(viewport_id).or_default()
    }
}

// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct Context(Arc<RwLock<ContextImpl>>);

impl core::fmt::Debug for Context {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Context").finish_non_exhaustive()
    }
}

impl core::cmp::PartialEq for Context {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Default for Context {
    fn default() -> Self {
        let ctx_impl = ContextImpl {
            embed_viewports: true,
            viewports: core::iter::once((ViewportId::ROOT, ViewportState::default())).collect(),
            ..Default::default()
        };
        let ctx = Self(Arc::new(RwLock::new(ctx_impl)));

        ctx.add_plugin(plugin::CallbackPlugin::default());

        // Register built-in plugins:
        ctx.add_plugin(crate::debug_text::DebugTextPlugin::default());
        ctx.add_plugin(crate::text_selection::LabelSelectionState::default());
        ctx.add_plugin(crate::DragAndDrop::default());

        // Register the default theme for all built-in widgets:
        theme::DefaultStyle::register(&ctx);

        ctx
    }
}

impl Context {
    pub fn add_glyph_rasterizer(&self, glyph_rasterizer: GlyphRasterizer) {
        let changed = self.write(|ctx| {
            let changed = glyph_rasterizer.insert_into(&mut ctx.glyph_rasterizers);
            ctx.reload_fonts |= changed;
            changed
        });
        if changed {
            self.apply_font_changes_now_if_unused();
            self.request_repaint();
        }
    }

    pub fn set_glyph_rasterizers(&self, glyph_rasterizers: Vec<GlyphRasterizer>) {
        self.write(|ctx| {
            ctx.glyph_rasterizers = glyph_rasterizers;
            ctx.reload_fonts = true;
        });
        self.apply_font_changes_now_if_unused();
        self.request_repaint();
    }

    pub fn add_font_provider(&self, font_provider: Arc<dyn FontProvider>) {
        self.write(|ctx| {
            ctx.font_providers.push(font_provider);
            ctx.reload_fonts = true;
        });
        self.apply_font_changes_now_if_unused();
        self.request_repaint();
    }

    pub fn set_font_providers(&self, font_providers: Vec<Arc<dyn FontProvider>>) {
        self.write(|ctx| {
            ctx.font_providers = font_providers;
            ctx.reload_fonts = true;
        });
        self.apply_font_changes_now_if_unused();
        self.request_repaint();
    }

    pub fn set_missing_glyph_policy(&self, policy: MissingGlyphPolicy) {
        let changed = self.write(|ctx| {
            let changed = ctx.missing_glyph_policy != policy;
            ctx.missing_glyph_policy = policy;
            ctx.reload_fonts |= changed;
            changed
        });
        if changed {
            self.apply_font_changes_now_if_unused();
            self.request_repaint();
        }
    }

    pub fn missing_glyph_policy(&self) -> MissingGlyphPolicy {
        self.read(|ctx| ctx.missing_glyph_policy)
    }

    fn read<R>(&self, reader: impl FnOnce(&ContextImpl) -> R) -> R {
        reader(&self.0.read())
    }

    fn write<R>(&self, writer: impl FnOnce(&mut ContextImpl) -> R) -> R {
        writer(&mut self.0.write())
    }

    #[must_use]
    pub fn run_ui(&self, new_input: RawInput, mut run_ui: impl FnMut(&mut Ui)) -> FullOutput {
        self.run_pass(new_input, |ctx| ctx.root_ui(|ui| run_ui(ui)))
    }

    #[must_use]
    pub fn run_pass(&self, new_input: RawInput, mut run_pass: impl FnMut(&Self)) -> FullOutput {
        self.run_pass_dyn(new_input, &mut run_pass)
    }

    #[must_use]
    fn run_pass_dyn(&self, new_input: RawInput, run_pass: &mut dyn FnMut(&Self)) -> FullOutput {
        let plugins = self.read(|ctx| ctx.plugins.ordered_plugins());
        self.run_dyn(new_input, &mut |ctx| {
            ctx.root_ui(|ui| plugins.on_begin_pass(ui));
            run_pass(ctx);
            ctx.root_ui(|ui| plugins.on_end_pass(ui));
        })
    }

    pub fn root_ui<R>(&self, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
        let mut root_ui = self.take_root_ui();
        let result = add_contents(&mut root_ui);
        self.write(|ctx| ctx.viewport().root_ui = RootUi::Available(root_ui));
        result
    }

    fn take_root_ui(&self) -> Ui {
        let root_ui =
            self.write(|ctx| core::mem::replace(&mut ctx.viewport().root_ui, RootUi::Borrowed));
        match root_ui {
            RootUi::Available(root_ui) => root_ui,
            RootUi::Pending => Ui::new(
                self.clone(),
                self.viewport_id().root_ui_id(),
                UiBuilder::new()
                    .layer_id(LayerId::background())
                    .max_rect(self.viewport_rect()),
            ),
            RootUi::Borrowed => {
                panic!(
                    "Context::root_ui was called while the root Ui was already borrowed. \
                     You are probably calling it from within `Context::run_ui` or `Context::root_ui`. \
                     Use the `&mut Ui` you were given instead."
                );
            }
        }
    }

    fn finish_root_ui(&self) {
        let root_ui = self.write(|ctx| core::mem::take(&mut ctx.viewport().root_ui));
        match root_ui {
            RootUi::Pending => {}
            RootUi::Available(root_ui) => {
                self.pass_state_mut(|state| {
                    state.root_ui_available_rect = Some(root_ui.available_rect_before_wrap());
                    state.root_ui_min_rect = Some(root_ui.min_rect());
                });
                // Drop outside of the lock, since `Ui::drop` locks the `Context`.
                drop(root_ui);
            }
            RootUi::Borrowed => {
                log::error!("Context::end_pass was called while the root Ui was borrowed");
            }
        }
    }

    #[must_use]
    fn run_dyn(&self, mut new_input: RawInput, run_ui: &mut dyn FnMut(&Self)) -> FullOutput {
        profiling::function_scope!();
        let viewport_id = new_input.viewport_id;
        let max_passes = self.write(|ctx| ctx.memory.options.max_passes.get());

        let mut output = FullOutput::default();
        debug_assert_eq!(
            output.platform_output.num_completed_passes, 0,
            "output must be fresh, but had {} passes",
            output.platform_output.num_completed_passes
        );

        loop {
            profiling::scope!(
                "pass",
                output
                    .platform_output
                    .num_completed_passes
                    .to_string()
                    .as_str()
            );

            // We must move the `num_passes` (back) to the viewport output so that [`Self::will_discard`]
            // has access to the latest pass count.
            self.write(|ctx| {
                let viewport = ctx.viewport_for(viewport_id);
                viewport.output.num_completed_passes =
                    core::mem::take(&mut output.platform_output.num_completed_passes);
                output.platform_output.request_discard_reasons.clear();
            });

            self.begin_pass(new_input.take());
            run_ui(self);
            output.append(self.end_pass());
            debug_assert!(
                0 < output.platform_output.num_completed_passes,
                "Completed passes was lower than 0, was {}",
                output.platform_output.num_completed_passes
            );

            if !output.platform_output.requested_discard() {
                break; // no need for another pass
            }

            if max_passes <= output.platform_output.num_completed_passes {
                log::debug!(
                    "Ignoring call request_discard, because max_passes={max_passes}. Requested from {:?}",
                    output.platform_output.request_discard_reasons
                );

                break;
            }
        }

        self.write(|ctx| {
            let did_multipass = 1 < output.platform_output.num_completed_passes;
            let viewport = ctx.viewport_for(viewport_id);
            if did_multipass {
                viewport.num_multipass_in_row += 1;
            } else {
                viewport.num_multipass_in_row = 0;
            }
            viewport.repaint.cumulative_frame_nr += 1;
        });

        output
    }

    #[must_use]
    pub fn run_logic(&self, new_input: &RawInput, logic: impl FnOnce(&Self)) -> LogicOutput {
        profiling::function_scope!();

        let viewport_id = new_input.viewport_id;

        self.write(|ctx| {
            // Consume any outstanding repaint request, so that a new request from `logic`
            // reaches the integration instead of being considered already served:
            ctx.begin_pass_repaint_logic(viewport_id);

            // Tell `logic` about the windows, but leave the ui input alone:
            let raw = &mut ctx.viewport_for(viewport_id).input.raw;
            raw.viewport_id = viewport_id;
            raw.viewports = new_input.viewports.clone();
            raw.focused = new_input.focused;
        });

        logic(self);

        self.write(|ctx| LogicOutput {
            platform_output: core::mem::take(&mut ctx.viewport_for(viewport_id).output),
            viewport_commands: ctx
                .viewports
                .iter_mut()
                .filter(|(_, viewport)| !viewport.commands.is_empty())
                .map(|(&id, viewport)| (id, core::mem::take(&mut viewport.commands)))
                .collect(),
        })
    }

    pub fn begin_pass(&self, mut new_input: RawInput) {
        profiling::function_scope!();

        let plugins = self.read(|ctx| ctx.plugins.ordered_plugins());
        plugins.on_input(self, &mut new_input);

        self.write(|ctx| ctx.begin_pass(new_input));
    }
}

impl Context {
    #[inline]
    pub fn input<R>(&self, reader: impl FnOnce(&InputState) -> R) -> R {
        self.write(move |ctx| reader(&ctx.viewport().input))
    }

    #[inline]
    pub fn input_for<R>(&self, id: ViewportId, reader: impl FnOnce(&InputState) -> R) -> R {
        self.write(move |ctx| reader(&ctx.viewport_for(id).input))
    }

    #[inline]
    pub fn input_mut<R>(&self, writer: impl FnOnce(&mut InputState) -> R) -> R {
        self.input_mut_for(self.viewport_id(), writer)
    }

    #[inline]
    pub fn input_mut_for<R>(&self, id: ViewportId, writer: impl FnOnce(&mut InputState) -> R) -> R {
        self.write(move |ctx| writer(&mut ctx.viewport_for(id).input))
    }

    #[inline]
    pub fn memory<R>(&self, reader: impl FnOnce(&Memory) -> R) -> R {
        self.read(move |ctx| reader(&ctx.memory))
    }

    #[inline]
    pub fn memory_mut<R>(&self, writer: impl FnOnce(&mut Memory) -> R) -> R {
        self.write(move |ctx| writer(&mut ctx.memory))
    }

    #[inline]
    pub fn data<R>(&self, reader: impl FnOnce(&IdTypeMap) -> R) -> R {
        self.read(move |ctx| reader(&ctx.memory.data))
    }

    #[inline]
    pub fn data_mut<R>(&self, writer: impl FnOnce(&mut IdTypeMap) -> R) -> R {
        self.write(move |ctx| writer(&mut ctx.memory.data))
    }

    #[inline]
    pub fn graphics_mut<R>(&self, writer: impl FnOnce(&mut GraphicLayers) -> R) -> R {
        self.write(move |ctx| writer(&mut ctx.viewport().graphics))
    }

    #[inline]
    pub fn graphics<R>(&self, reader: impl FnOnce(&GraphicLayers) -> R) -> R {
        self.write(move |ctx| reader(&ctx.viewport().graphics))
    }

    #[inline]
    pub fn output<R>(&self, reader: impl FnOnce(&PlatformOutput) -> R) -> R {
        self.write(move |ctx| reader(&ctx.viewport().output))
    }

    #[inline]
    pub fn output_mut<R>(&self, writer: impl FnOnce(&mut PlatformOutput) -> R) -> R {
        self.write(move |ctx| writer(&mut ctx.viewport().output))
    }

    #[inline]
    pub(crate) fn pass_state<R>(&self, reader: impl FnOnce(&PassState) -> R) -> R {
        self.write(move |ctx| reader(&ctx.viewport().this_pass))
    }

    #[inline]
    pub(crate) fn pass_state_mut<R>(&self, writer: impl FnOnce(&mut PassState) -> R) -> R {
        self.write(move |ctx| writer(&mut ctx.viewport().this_pass))
    }

    #[inline]
    pub(crate) fn prev_pass_state<R>(&self, reader: impl FnOnce(&PassState) -> R) -> R {
        self.write(move |ctx| reader(&ctx.viewport().prev_pass))
    }

    #[inline]
    pub fn fonts<R>(&self, reader: impl FnOnce(&FontsView<'_>) -> R) -> R {
        self.write(move |ctx| {
            let pixels_per_point = ctx.pixels_per_point();
            let viewport_id = ctx.viewport_id();
            reader(&ctx.fonts_or_create().with_pixels_per_point_for_viewport(
                pixels_per_point,
                ViewportKey::new(viewport_id.0.value()),
            ))
        })
    }

    #[inline]
    pub fn fonts_mut<R>(&self, reader: impl FnOnce(&mut FontsView<'_>) -> R) -> R {
        self.write(move |ctx| {
            let pixels_per_point = ctx.pixels_per_point();
            let viewport_id = ctx.viewport_id();
            reader(
                &mut ctx.fonts_or_create().with_pixels_per_point_for_viewport(
                    pixels_per_point,
                    ViewportKey::new(viewport_id.0.value()),
                ),
            )
        })
    }

    #[inline]
    pub fn options<R>(&self, reader: impl FnOnce(&Options) -> R) -> R {
        self.read(move |ctx| reader(&ctx.memory.options))
    }

    #[inline]
    pub fn options_mut<R>(&self, writer: impl FnOnce(&mut Options) -> R) -> R {
        self.write(move |ctx| writer(&mut ctx.memory.options))
    }

    #[inline]
    pub fn tessellation_options<R>(&self, reader: impl FnOnce(&TessellationOptions) -> R) -> R {
        self.read(move |ctx| reader(&ctx.memory.options.tessellation_options))
    }

    #[inline]
    pub fn tessellation_options_mut<R>(
        &self,
        writer: impl FnOnce(&mut TessellationOptions) -> R,
    ) -> R {
        self.write(move |ctx| writer(&mut ctx.memory.options.tessellation_options))
    }

    pub fn check_for_id_clash(&self, id: Id, new_rect: Rect, what: &str) {
        let prev_rect = self.pass_state_mut(move |state| state.used_ids.insert(id, new_rect));

        if !self.options(|opt| opt.warn_on_id_clash) {
            return;
        }

        let Some(prev_rect) = prev_rect else { return };

        // It is ok to reuse the same ID for e.g. a frame around a widget,
        // or to check for interaction with the same widget twice:
        let is_same_rect = prev_rect.expand(0.1).contains_rect(new_rect)
            || new_rect.expand(0.1).contains_rect(prev_rect);
        if is_same_rect {
            return;
        }

        let show_error = |widget_rect: Rect, text: String| {
            let content_rect = self.content_rect();

            let text = format!("🔥 {text}");
            let color = self.global_style().visuals.error_fg_color;
            let painter = self.debug_painter();
            painter.rect_stroke(widget_rect, 0.0, (1.0, color), StrokeKind::Outside);

            let below = widget_rect.bottom() + 32.0 < content_rect.bottom();

            let text_rect = if below {
                painter.debug_text(
                    widget_rect.left_bottom() + vec2(0.0, 2.0),
                    Align2::LEFT_TOP,
                    color,
                    text,
                )
            } else {
                painter.debug_text(
                    widget_rect.left_top() - vec2(0.0, 2.0),
                    Align2::LEFT_BOTTOM,
                    color,
                    text,
                )
            };

            if let Some(pointer_pos) = self.pointer_hover_pos()
                && text_rect.contains(pointer_pos)
            {
                let tooltip_pos = if below {
                    text_rect.left_bottom() + vec2(2.0, 4.0)
                } else {
                    text_rect.left_top() + vec2(2.0, -4.0)
                };

                painter.error(
                        tooltip_pos,
                        format!("Widget is {} this text.\n\n\
                             ID clashes happens when things like Windows or CollapsingHeaders share names,\n\
                             or when things like Plot and Grid:s aren't given unique id_salt:s.\n\n\
                             Sometimes the solution is to use ui.push_id.",
                                if below { "above" } else { "below" }),
                    );
            }
        };

        let id_str = id.short_debug_format();

        if prev_rect.min.distance(new_rect.min) < 4.0 {
            show_error(new_rect, format!("Double use of {what} ID {id_str}"));
        } else {
            show_error(prev_rect, format!("First use of {what} ID {id_str}"));
            show_error(new_rect, format!("Second use of {what} ID {id_str}"));
        }
    }

    // ---------------------------------------------------------------------

    pub(crate) fn create_widget(
        &self,
        w: WidgetRect,
        allow_focus: bool,
        options: crate::InteractOptions,
    ) -> Response {
        debug_assert!(!w.rect.any_nan(), "widget rect is NaN: {:?}", w.rect);

        let interested_in_focus = w.enabled
            && w.sense.is_focusable()
            && self.memory(|mem| mem.allows_interaction(w.layer_id));

        // Remember this widget
        self.write(|ctx| {
            let viewport = ctx.viewport();

            // We add all widgets here, even non-interactive ones,
            // because we need this list not only for checking for blocking widgets,
            // but also to know when we have reached the widget we are checking for cover.
            viewport.this_pass.widgets.insert(w.layer_id, w, options);

            if allow_focus && interested_in_focus {
                ctx.memory.interested_in_focus(w.id, w.layer_id);
            }
        });

        if allow_focus && !interested_in_focus {
            // Not interested or allowed input:
            self.memory_mut(|mem| mem.ignore_focus(w.id));
        }

        if w.sense.interactive() || w.sense.is_focusable() {
            self.check_for_id_clash(w.id, w.rect, "widget");
        }

        #[allow(clippy::allow_attributes, clippy::let_and_return)]
        let res = self.get_response(w);

        // Only when the widget itself is shown, not in `get_response`:
        // `read_response` and `Ui::widget_style` read a response before the widget runs,
        // and a `TextEdit` that lost focus there would drop its selection
        // before the widget that was clicked could use it.
        self.surrender_focus_if_clicked_elsewhere(&res);

        #[cfg(debug_assertions)]
        if res.contains_pointer() {
            let plugins = self.read(|ctx| ctx.plugins.ordered_plugins());
            plugins.on_widget_under_pointer(self, &w);
        }

        if allow_focus && w.sense.is_focusable() {
            // Make sure anything that can receive focus has an AccessKit node.
            // TODO(mwcampbell): For nodes that are filled from widget info,
            // some information is written to the node twice.
            self.accesskit_node_builder(w.id, |builder| res.fill_accesskit_node_common(builder));
        }

        // A `Ui` registers with `Rect::NOTHING` before its real rect is known; scrolling needs the real one.
        if w.rect == Rect::NOTHING {
            return res;
        }

        self.write(|ctx| {
            use crate::{Align, pass_state::ScrollTarget, style::ScrollAnimation};
            let viewport = ctx.viewport_for(ctx.viewport_id());

            viewport
                .input
                .consume_accesskit_action_requests(res.id, |request| {
                    use accesskit::Action;

                    // TODO(lucasmerlin): Correctly handle the scroll unit:
                    // https://github.com/AccessKit/accesskit/blob/e639c0e0d8ccbfd9dff302d972fa06f9766d608e/common/src/lib.rs#L2621
                    const DISTANCE: f32 = 100.0;

                    match &request.action {
                        Action::ScrollIntoView => {
                            viewport.this_pass.scroll_target = [
                                Some(ScrollTarget::new(
                                    res.rect.x_range(),
                                    Some(Align::Center),
                                    ScrollAnimation::none(),
                                )),
                                Some(ScrollTarget::new(
                                    res.rect.y_range(),
                                    Some(Align::Center),
                                    ScrollAnimation::none(),
                                )),
                            ];
                        }
                        Action::ScrollDown => {
                            viewport.this_pass.scroll_delta.0 += DISTANCE * Vec2::UP;
                        }
                        Action::ScrollUp => {
                            viewport.this_pass.scroll_delta.0 += DISTANCE * Vec2::DOWN;
                        }
                        Action::ScrollLeft => {
                            viewport.this_pass.scroll_delta.0 += DISTANCE * Vec2::LEFT;
                        }
                        Action::ScrollRight => {
                            viewport.this_pass.scroll_delta.0 += DISTANCE * Vec2::RIGHT;
                        }
                        _ => return false,
                    }
                    true
                });
        });

        res
    }

    pub fn allow_widget_id_changes_in(&self, rect: Rect) {
        #[cfg(debug_assertions)]
        self.pass_state_mut(|state| state.widget_id_change_warning_exclusions.push(rect));

        #[cfg(not(debug_assertions))]
        let _ = (self, rect);
    }

    pub fn read_response(&self, id: Id) -> Option<Response> {
        self.write(|ctx| {
            let viewport = ctx.viewport();
            let widget_rect = viewport
                .this_pass
                .widgets
                .get(id)
                .or_else(|| viewport.prev_pass.widgets.get(id))
                .copied();
            widget_rect.map(|mut rect| {
                // If the Rect is invalid the Ui hasn't registered its final Rect yet.
                // We return the Rect from last frame instead.
                if !(rect.rect.is_positive() && rect.rect.is_finite())
                    && let Some(prev_rect) = viewport.prev_pass.widgets.get(id)
                {
                    rect.rect = prev_rect.rect;
                }
                rect
            })
        })
        .map(|widget_rect| self.get_response(widget_rect))
    }

    #[must_use]
    pub fn interactive_rects_last_pass(&self) -> Vec<Rect> {
        self.read(|ctx| {
            let Some(viewport) = ctx.viewports.get(&ctx.viewport_id()) else {
                return Vec::new();
            };

            let mut layers: Vec<LayerId> = viewport.prev_pass.widgets.layer_ids().collect();
            layers.sort_by(|&a, &b| ctx.memory.areas().compare_order(a, b));

            let mut rects = Vec::new();
            for layer_id in layers {
                if !ctx.memory.allows_interaction(layer_id) {
                    continue;
                }

                let to_global = ctx.memory.to_global.get(&layer_id).copied();
                for widget in viewport.prev_pass.widgets.get_layer(layer_id) {
                    if !widget.enabled || !widget.sense.interactive() {
                        continue;
                    }

                    let rect = if let Some(to_global) = to_global {
                        to_global * widget.interact_rect
                    } else {
                        widget.interact_rect
                    };
                    if rect.is_positive() && rect.is_finite() {
                        rects.push(rect);
                    }
                }
            }
            rects
        })
    }

    fn surrender_focus_if_clicked_elsewhere(&self, res: &Response) {
        self.write(|ctx| {
            let surrender_focus_on = ctx.memory.options.input_options.surrender_focus_on;
            let pointer = &ctx.viewport().input.pointer;
            let should_surrender_focus = match surrender_focus_on {
                SurrenderFocusOn::Presses => pointer.any_pressed(),
                SurrenderFocusOn::Clicks => pointer.any_click(),
                SurrenderFocusOn::Never => false,
            };
            if should_surrender_focus && !res.hovered() && ctx.memory.has_focus(res.id) {
                ctx.memory.surrender_focus(res.id);
            }
        });
    }

    pub(crate) fn get_response(&self, widget_rect: WidgetRect) -> Response {
        use response::Flags;

        let WidgetRect {
            id,
            parent_id: _,
            layer_id,
            rect,
            interact_rect,
            sense,
            enabled,
            visible,
        } = widget_rect;

        // previous pass + "highlight next pass" == "highlight this pass"
        let highlighted = self.prev_pass_state(|fs| fs.highlight_next_pass.contains(&id));

        let mut res = Response {
            ctx: self.clone(),
            layer_id,
            id,
            rect,
            interact_rect,
            sense,
            flags: Flags::empty(),
            interact_pointer_pos_or_nan: Pos2::NAN,
            intrinsic_size_or_nan: Vec2::NAN,
        };

        res.flags.set(Flags::ENABLED, enabled);
        res.flags.set(Flags::VISIBLE, visible);
        res.flags.set(Flags::HIGHLIGHTED, highlighted);

        self.write(|ctx| {
            let viewport = ctx.viewports.entry(ctx.viewport_id()).or_default();

            res.flags.set(
                Flags::CONTAINS_POINTER,
                viewport.interact_widgets.contains_pointer.contains(&id),
            );

            let input = &viewport.input;
            let memory = &mut ctx.memory;

            if enabled
                && sense.senses_click()
                && memory.has_focus(id)
                && (input.key_pressed(Key::Space) || input.key_pressed(Key::Enter))
            {
                // Space/enter works like a primary click for e.g. selected buttons
                res.flags.set(Flags::FAKE_PRIMARY_CLICKED, true);
            }

            if enabled
                && sense.senses_click()
                && input.has_accesskit_action_request(id, accesskit::Action::Click)
            {
                res.flags.set(Flags::FAKE_PRIMARY_CLICKED, true);
            }

            if enabled && sense.senses_click() && Some(id) == viewport.interact_widgets.long_touched
            {
                res.flags.set(Flags::LONG_TOUCHED, true);
            }

            let interaction = memory.interaction();

            res.flags.set(
                Flags::IS_POINTER_BUTTON_DOWN_ON,
                interaction.potential_click_id == Some(id)
                    || interaction.potential_drag_id == Some(id),
            );

            if res.enabled() {
                res.flags.set(
                    Flags::HOVERED,
                    viewport.interact_widgets.hovered.contains(&id),
                );
                res.flags.set(
                    Flags::DRAGGED,
                    Some(id) == viewport.interact_widgets.dragged,
                );
                res.flags.set(
                    Flags::DRAG_STARTED,
                    Some(id) == viewport.interact_widgets.drag_started,
                );
                res.flags.set(
                    Flags::DRAG_STOPPED,
                    Some(id) == viewport.interact_widgets.drag_stopped,
                );
            }

            let clicked = Some(id) == viewport.interact_widgets.clicked;
            for pointer_event in &input.pointer.pointer_events {
                match pointer_event {
                    PointerEvent::Moved(_) | PointerEvent::Pressed { .. } => {}
                    PointerEvent::Released { click, .. } => {
                        if enabled && sense.senses_click() && clicked && click.is_some() {
                            res.flags.set(Flags::CLICKED, true);
                        }

                        res.flags.set(Flags::IS_POINTER_BUTTON_DOWN_ON, false);
                        res.flags.set(Flags::DRAGGED, false);
                    }
                }
            }

            // is_pointer_button_down_on is false when released, but we want interact_pointer_pos
            // to still work.
            let is_interacted_with = res.is_pointer_button_down_on()
                || res.long_touched()
                || clicked
                || res.drag_stopped();
            if is_interacted_with && let Some(mut pos) = input.pointer.interact_pos() {
                if let Some(to_global) = memory.to_global.get(&res.layer_id) {
                    pos = to_global.inverse() * pos;
                }
                res.interact_pointer_pos_or_nan = pos;
            }

            if input.pointer.any_down() && !is_interacted_with {
                // We don't hover widgets while interacting with *other* widgets:
                res.flags.set(Flags::HOVERED, false);
            }
        });

        res
    }

    #[inline]
    pub fn register_widget_info(&self, id: Id, make_info: impl Fn() -> crate::WidgetInfo) {
        #[cfg(debug_assertions)]
        self.write(|ctx| {
            if ctx.memory.options.style().debug.show_interactive_widgets {
                ctx.viewport().this_pass.widgets.set_info(id, make_info());
            }
        });

        #[cfg(not(debug_assertions))]
        {
            _ = (self, id, make_info);
        }
    }

    pub fn layer_painter(&self, layer_id: LayerId) -> Painter {
        let content_rect = self.content_rect();
        Painter::new(self.clone(), layer_id, content_rect)
    }

    pub fn debug_painter(&self) -> Painter {
        Self::layer_painter(self, LayerId::debug())
    }

    pub fn is_inspecting_widgets(&self) -> bool {
        cfg_select! {
            debug_assertions => {
                self.global_style().debug.debug_on_hover_with_all_modifiers
                    && self.input(|i| i.modifiers.all())
            }
            _ => {
                _ = self;
                false
            }
        }
    }

    #[track_caller]
    pub fn debug_text(&self, text: impl Into<WidgetText>) {
        crate::debug_text::print(self, text);
    }

    pub fn time(&self) -> f64 {
        self.input(|i| i.time)
    }

    pub fn os(&self) -> OperatingSystem {
        self.read(|ctx| ctx.os)
    }

    pub fn set_os(&self, os: OperatingSystem) {
        self.write(|ctx| ctx.os = os);
    }

    pub fn set_cursor_icon(&self, cursor_icon: CursorIcon) {
        self.output_mut(|o| o.cursor_icon = cursor_icon);
    }

    pub fn set_cursor_image(&self, image: Option<crate::CustomCursorImage>) {
        self.output_mut(|o| o.cursor_image = image);
    }

    pub fn send_cmd(&self, cmd: crate::OutputCommand) {
        self.output_mut(|o| o.commands.push(cmd));
    }

    pub fn open_url(&self, open_url: crate::OpenUrl) {
        self.send_cmd(crate::OutputCommand::OpenUrl(open_url));
    }

    pub fn copy_text(&self, text: String) {
        self.send_cmd(crate::OutputCommand::CopyText(text));
    }

    pub fn copy_image(&self, image: crate::ColorImage) {
        self.send_cmd(crate::OutputCommand::CopyImage(image));
    }

    fn can_show_modifier_symbols(&self) -> bool {
        let ModifierNames {
            alt,
            ctrl,
            shift,
            mac_cmd,
            ..
        } = ModifierNames::SYMBOLS;

        let font_id = TextStyle::Body.resolve(&self.global_style());
        self.fonts_mut(|f| {
            [alt, ctrl, shift, mac_cmd]
                .iter()
                .all(|symbols| f.has_glyphs(&font_id, symbols))
        })
    }

    pub fn format_modifiers(&self, modifiers: Modifiers) -> String {
        let os = self.os();

        let is_mac = os.is_mac();

        if is_mac && self.can_show_modifier_symbols() {
            ModifierNames::SYMBOLS.format(&modifiers, is_mac)
        } else {
            ModifierNames::NAMES.format(&modifiers, is_mac)
        }
    }

    pub fn format_shortcut(&self, shortcut: &KeyboardShortcut) -> String {
        let os = self.os();

        let is_mac = os.is_mac();

        if is_mac && self.can_show_modifier_symbols() {
            shortcut.format(&ModifierNames::SYMBOLS, is_mac)
        } else {
            shortcut.format(&ModifierNames::NAMES, is_mac)
        }
    }

    pub fn cumulative_frame_nr(&self) -> u64 {
        self.cumulative_frame_nr_for(self.viewport_id())
    }

    pub fn cumulative_frame_nr_for(&self, id: ViewportId) -> u64 {
        self.read(|ctx| {
            ctx.viewports
                .get(&id)
                .map(|v| v.repaint.cumulative_frame_nr)
                .unwrap_or_else(|| {
                    debug_assert!(
                        false,
                        "cumulative_frame_nr_for failed to find the viewport {id:?}"
                    );
                    0
                })
        })
    }

    pub fn cumulative_pass_nr(&self) -> u64 {
        self.cumulative_pass_nr_for(self.viewport_id())
    }

    pub fn cumulative_pass_nr_for(&self, id: ViewportId) -> u64 {
        self.read(|ctx| {
            ctx.viewports
                .get(&id)
                .map_or(0, |v| v.repaint.cumulative_pass_nr)
        })
    }

    pub fn current_pass_index(&self) -> usize {
        self.output(|o| o.num_completed_passes)
    }

    #[track_caller]
    pub fn request_repaint(&self) {
        self.request_repaint_of(self.viewport_id());
    }

    #[track_caller]
    pub fn request_repaint_of(&self, id: ViewportId) {
        let cause = RepaintCause::new();
        self.write(|ctx| ctx.request_repaint(id, cause));
    }

    #[track_caller]
    pub fn request_repaint_after(&self, duration: Duration) {
        self.request_repaint_after_for(duration, self.viewport_id());
    }

    #[track_caller]
    pub fn request_repaint_after_secs(&self, seconds: f32) {
        if let Ok(duration) = core::time::Duration::try_from_secs_f32(seconds) {
            self.request_repaint_after(duration);
        }
    }

    #[track_caller]
    pub fn request_repaint_after_for(&self, duration: Duration, id: ViewportId) {
        let cause = RepaintCause::new();
        self.write(|ctx| ctx.request_repaint_after(duration, id, cause));
    }

    #[must_use]
    pub fn requested_repaint_last_pass(&self) -> bool {
        self.requested_repaint_last_pass_for(&self.viewport_id())
    }

    #[must_use]
    pub fn requested_repaint_last_pass_for(&self, viewport_id: &ViewportId) -> bool {
        self.read(|ctx| ctx.requested_immediate_repaint_prev_pass(viewport_id))
    }

    #[must_use]
    pub fn has_requested_repaint(&self) -> bool {
        self.has_requested_repaint_for(&self.viewport_id())
    }

    #[must_use]
    pub fn has_requested_repaint_for(&self, viewport_id: &ViewportId) -> bool {
        self.read(|ctx| ctx.has_requested_repaint(viewport_id))
    }

    pub fn repaint_causes(&self) -> Vec<RepaintCause> {
        self.read(|ctx| {
            ctx.viewports
                .get(&ctx.viewport_id())
                .map(|v| v.repaint.prev_causes.clone())
        })
        .unwrap_or_default()
    }

    pub fn set_request_repaint_callback(
        &self,
        callback: impl Fn(RequestRepaintInfo) + Send + Sync + 'static,
    ) {
        let callback = Box::new(callback);
        self.write(|ctx| ctx.request_repaint_callback = Some(callback));
    }

    pub fn set_repaint_observer(
        &self,
        observer: impl Fn(RequestRepaintInfo) + Send + Sync + 'static,
    ) {
        let observer = Box::new(observer);
        self.write(|ctx| ctx.repaint_observer = Some(observer));
    }

    #[track_caller]
    pub fn request_discard(&self, reason: impl Into<Cow<'static, str>>) {
        let cause = RepaintCause::new_reason(reason);
        self.output_mut(|o| o.request_discard_reasons.push(cause));

        log::trace!(
            "request_discard: {}",
            if self.will_discard() {
                "allowed"
            } else {
                "denied"
            }
        );
    }

    pub fn will_discard(&self) -> bool {
        self.write(|ctx| {
            let vp = ctx.viewport();
            // NOTE: `num_passes` is incremented
            vp.output.requested_discard()
                && vp.output.num_completed_passes + 1 < ctx.memory.options.max_passes.get()
        })
    }
}

impl Context {
    pub fn on_begin_pass(&self, debug_name: &'static str, cb: plugin::ContextCallback) {
        self.with_plugin(|p: &mut crate::plugin::CallbackPlugin| {
            p.on_begin_plugins.push((debug_name, cb));
        });
    }

    pub fn on_end_pass(&self, debug_name: &'static str, cb: plugin::ContextCallback) {
        self.with_plugin(|p: &mut crate::plugin::CallbackPlugin| {
            p.on_end_plugins.push((debug_name, cb));
        });
    }

    pub fn add_plugin(&self, plugin: impl plugin::Plugin + 'static) {
        let handle = plugin::PluginHandle::new(plugin);

        let added = self.write(|ctx| ctx.plugins.add(Arc::clone(&handle)));

        if added {
            handle.lock().dyn_plugin_mut().setup(self);
        }
    }

    pub fn on_exit(&self) {
        let plugins = self.write(|ctx| {
            if ctx.called_on_exit {
                None
            } else {
                ctx.called_on_exit = true;
                Some(ctx.plugins.ordered_plugins())
            }
        });

        if let Some(plugins) = plugins {
            plugins.on_exit(self);
        }
    }

    pub fn with_plugin<T: plugin::Plugin + 'static, R>(
        &self,
        f: impl FnOnce(&mut T) -> R,
    ) -> Option<R> {
        let plugin = self.read(|ctx| ctx.plugins.get(core::any::TypeId::of::<T>()));
        plugin.map(|plugin| f(plugin.lock().typed_plugin_mut()))
    }

    pub fn plugin<T: plugin::Plugin>(&self) -> TypedPluginHandle<T> {
        if let Some(plugin) = self.plugin_opt() {
            plugin
        } else {
            panic!("Plugin of type {:?} not found", core::any::type_name::<T>());
        }
    }

    pub fn plugin_opt<T: plugin::Plugin>(&self) -> Option<TypedPluginHandle<T>> {
        let plugin = self.read(|ctx| ctx.plugins.get(core::any::TypeId::of::<T>()));
        plugin.map(TypedPluginHandle::new)
    }

    pub fn plugin_or_default<T: plugin::Plugin + Default>(&self) -> TypedPluginHandle<T> {
        if let Some(plugin) = self.plugin_opt() {
            plugin
        } else {
            let default_plugin = T::default();
            self.add_plugin(default_plugin);
            self.plugin()
        }
    }
}

impl Context {
    #[cfg_attr(not(feature = "experimental"), doc(hidden))]
    pub fn add_widget_theme<S: WidgetStyle + 'static>(
        &self,
        theme: impl theme::StyleProvider<S> + Send + Sync + 'static,
    ) {
        self.write(|ctx| ctx.themes.register::<S>(theme, false));
    }

    #[cfg_attr(not(feature = "experimental"), doc(hidden))]
    pub fn replace_widget_theme<S: WidgetStyle + 'static>(
        &self,
        theme: impl theme::StyleProvider<S> + Send + Sync + 'static,
    ) {
        self.write(|ctx| ctx.themes.register::<S>(theme, true));
    }

    #[cfg_attr(not(feature = "experimental"), doc(hidden))]
    pub fn get_widget_style<S: WidgetStyle + Clone + 'static>(
        &self,
        modifiers: &StyleArgs<'_>,
    ) -> S {
        let theme = self.read(move |ctx| ctx.themes.get::<S>());
        theme.lock().style(modifiers)
    }
}

impl Context {
    pub fn set_fonts(&self, font_definitions: FontDefinitions) {
        profiling::function_scope!();

        let update_fonts = self.read(|ctx| {
            // NOTE: this comparison is expensive since it checks TTF data for equality
            // TODO(valadaptive): add_font only checks the *names* for equality. Change this?
            ctx.fonts
                .as_ref()
                .is_none_or(|fonts| fonts.definitions() != &font_definitions)
        });

        if update_fonts {
            self.memory_mut(|mem| mem.new_font_definitions = Some(font_definitions));
            self.apply_font_changes_now_if_unused();
        }
    }

    pub fn add_font(&self, new_font: FontInsert) {
        profiling::function_scope!();

        let mut update_fonts = true;

        self.read(|ctx| {
            if let Some(current_fonts) = ctx.fonts.as_ref()
                && current_fonts
                    .definitions()
                    .font_data
                    .contains_key(&new_font.name)
            {
                update_fonts = false; // no need to update
            }
        });

        if update_fonts {
            self.memory_mut(|mem| mem.add_fonts.push(new_font));
            self.apply_font_changes_now_if_unused();
        }
    }

    fn apply_font_changes_now_if_unused(&self) {
        self.write(|ctx| {
            let viewport_key = ViewportKey::new(ctx.viewport_id().0.value());
            let unused = ctx
                .fonts
                .as_ref()
                .is_some_and(|fonts| !fonts.used_since_begin_pass(viewport_key));
            if unused {
                ctx.update_fonts_mut();
            }
        });
    }

    pub fn system_theme(&self) -> Option<Theme> {
        self.memory(|mem| mem.options.system_theme)
    }

    pub fn theme(&self) -> Theme {
        self.options(|opt| opt.theme())
    }

    pub fn set_theme(&self, theme_preference: impl Into<crate::ThemePreference>) {
        self.options_mut(|opt| opt.theme_preference = theme_preference.into());
    }

    pub fn global_style(&self) -> Arc<Style> {
        self.options(|opt| Arc::clone(opt.style()))
    }

    pub fn global_style_mut(&self, mutate_style: impl FnOnce(&mut Style)) {
        self.options_mut(|opt| mutate_style(Arc::make_mut(opt.style_mut())));
    }

    pub fn set_global_style(&self, style: impl Into<Arc<Style>>) {
        self.options_mut(|opt| *opt.style_mut() = style.into());
    }

    pub fn all_styles_mut(&self, mut mutate_style: impl FnMut(&mut Style)) {
        self.options_mut(|opt| {
            mutate_style(Arc::make_mut(&mut opt.dark_style));
            mutate_style(Arc::make_mut(&mut opt.light_style));
        });
    }

    pub fn style_of(&self, theme: Theme) -> Arc<Style> {
        self.options(|opt| match theme {
            Theme::Dark => Arc::clone(&opt.dark_style),
            Theme::Light => Arc::clone(&opt.light_style),
        })
    }

    pub fn style_mut_of(&self, theme: Theme, mutate_style: impl FnOnce(&mut Style)) {
        self.options_mut(|opt| match theme {
            Theme::Dark => mutate_style(Arc::make_mut(&mut opt.dark_style)),
            Theme::Light => mutate_style(Arc::make_mut(&mut opt.light_style)),
        });
    }

    pub fn set_style_of(&self, theme: Theme, style: impl Into<Arc<Style>>) {
        let style = style.into();
        self.options_mut(|opt| match theme {
            Theme::Dark => opt.dark_style = style,
            Theme::Light => opt.light_style = style,
        });
    }

    pub fn set_visuals_of(&self, theme: Theme, visuals: crate::Visuals) {
        self.style_mut_of(theme, |style| style.visuals = visuals);
    }

    pub fn set_visuals(&self, visuals: crate::Visuals) {
        self.style_mut_of(self.theme(), |style| style.visuals = visuals);
    }

    #[inline(always)]
    pub fn pixels_per_point(&self) -> f32 {
        self.input(|i| i.pixels_per_point)
    }

    pub fn set_pixels_per_point(&self, pixels_per_point: f32) {
        if pixels_per_point != self.pixels_per_point() {
            self.set_zoom_factor(pixels_per_point / self.native_pixels_per_point().unwrap_or(1.0));
        }
    }

    #[inline(always)]
    pub fn native_pixels_per_point(&self) -> Option<f32> {
        self.input(|i| i.viewport().native_pixels_per_point)
    }

    #[inline(always)]
    pub fn zoom_factor(&self) -> f32 {
        self.options(|o| o.zoom_factor)
    }

    #[inline(always)]
    pub fn set_zoom_factor(&self, zoom_factor: f32) {
        let cause = RepaintCause::new();
        self.write(|ctx| {
            if ctx.memory.options.zoom_factor != zoom_factor {
                ctx.new_zoom_factor = Some(zoom_factor);
                #[expect(clippy::iter_over_hash_type)]
                for viewport_id in ctx.all_viewport_ids() {
                    ctx.request_repaint(viewport_id, cause.clone());
                }
            }
        });
    }

    pub fn load_texture(
        &self,
        name: impl Into<String>,
        image: impl Into<ImageData>,
        options: TextureOptions,
    ) -> TextureHandle {
        let name = name.into();
        let image = image.into();
        let max_texture_side = self.input(|i| i.max_texture_side);
        debug_assert!(
            image.width() <= max_texture_side && image.height() <= max_texture_side,
            "Texture {:?} has size {}x{}, but the maximum texture side is {}",
            name,
            image.width(),
            image.height(),
            max_texture_side
        );
        let tex_mngr = self.tex_manager();
        let tex_id = tex_mngr.write().alloc(name, image, options);
        TextureHandle::new(tex_mngr, tex_id)
    }

    pub fn load_texture_cached(
        &self,
        name: impl Into<String>,
        id: Id,
        image: impl Into<ImageData>,
        options: TextureOptions,
    ) -> TextureHandle {
        profiling::function_scope!();

        use crate::cache::FramePublisher;

        type TextureCache = FramePublisher<Id, (ImageData, TextureOptions, TextureHandle)>;

        let image = image.into();
        let cached: Option<(ImageData, TextureOptions, TextureHandle)> =
            self.memory_mut(|mem| mem.caches.cache::<TextureCache>().get(&id).cloned());

        let (image, handle) = match cached {
            Some((cached_image, cached_options, handle))
                if cached_image == image && cached_options == options =>
            {
                (cached_image, handle)
            }
            Some((_, _, mut handle)) => {
                handle.set(image.clone(), options);
                (image, handle)
            }
            None => {
                let handle = self.load_texture(name, image.clone(), options);
                (image, handle)
            }
        };

        // (Re-)publish to keep the entry from being evicted:
        self.memory_mut(|mem| {
            mem.caches
                .cache::<TextureCache>()
                .set(id, (image, options, handle.clone()));
        });

        handle
    }

    pub fn tex_manager(&self) -> Arc<RwLock<epaint::textures::TextureManager>> {
        self.read(|ctx| Arc::clone(&ctx.tex_manager.0))
    }

    // ---------------------------------------------------------------------

    pub(crate) fn constrain_window_rect_to_area(window: Rect, area: Rect) -> Rect {
        let mut pos = window.min;

        // Constrain to screen, unless window is too large to fit:
        let margin_x = (window.width() - area.width()).at_least(0.0);
        let margin_y = (window.height() - area.height()).at_least(0.0);

        pos.x = pos.x.at_most(area.right() + margin_x - window.width()); // move left if needed
        pos.x = pos.x.at_least(area.left() - margin_x); // move right if needed
        pos.y = pos.y.at_most(area.bottom() + margin_y - window.height()); // move right if needed
        pos.y = pos.y.at_least(area.top() - margin_y); // move down if needed

        Rect::from_min_size(pos, window.size()).round_ui()
    }
}

impl Context {
    #[must_use]
    pub fn end_pass(&self) -> FullOutput {
        profiling::function_scope!();

        self.finish_root_ui();

        if self.options(|o| o.zoom_with_keyboard) {
            crate::gui_zoom::zoom_with_keyboard(self);
        }

        for shortcut in self.options(|o| o.quit_shortcuts.clone()) {
            if self.input_mut(|i| i.consume_shortcut(&shortcut)) {
                self.send_viewport_cmd(ViewportCommand::Close);
            }
        }

        self.sync_window_theme();

        #[cfg(debug_assertions)]
        {
            self.debug_painting();
            crate::id::id_source::end_pass();
        }

        let mut output = self.write(|ctx| ctx.end_pass());

        let plugins = self.read(|ctx| ctx.plugins.ordered_plugins());
        plugins.on_output(self, &mut output);

        output
    }

    fn sync_window_theme(&self) {
        if !self.options(|o| o.sync_window_theme) {
            return;
        }

        use crate::{SystemTheme, ThemePreference};
        let window_theme = match self.options(|o| o.theme_preference) {
            ThemePreference::System => SystemTheme::SystemDefault,
            ThemePreference::Dark => SystemTheme::Dark,
            ThemePreference::Light => SystemTheme::Light,
        };

        let changed = self.write(|ctx| {
            let viewport = ctx.viewport();
            if viewport.last_sent_window_theme == Some(window_theme) {
                false
            } else {
                viewport.last_sent_window_theme = Some(window_theme);
                true
            }
        });

        if changed {
            self.send_viewport_cmd(ViewportCommand::SetTheme(window_theme));
        }
    }

    #[cfg(debug_assertions)]
    fn debug_painting(&self) {
        #![expect(clippy::iter_over_hash_type)] // ok to be sloppy in debug painting
        use core::fmt::Write as _;

        let paint_widget = |widget: &WidgetRect, text: &str, color: Color32| {
            let rect = widget.interact_rect;
            if rect.is_positive() {
                let painter = Painter::new(self.clone(), widget.layer_id, Rect::EVERYTHING);
                painter.debug_rect(rect, color, text);
            }
        };

        let paint_widget_id = |id: Id, text: &str, color: Color32| {
            if let Some(widget) =
                self.write(|ctx| ctx.viewport().this_pass.widgets.get(id).copied())
            {
                let text = format!("{text} - {id:?}");
                paint_widget(&widget, &text, color);
            }
        };

        if self.global_style().debug.show_interactive_widgets {
            // Show all interactive widgets:
            let rects = self.write(|ctx| ctx.viewport().this_pass.widgets.clone());
            for (layer_id, rects) in rects.layers() {
                let painter = Painter::new(self.clone(), *layer_id, Rect::EVERYTHING);
                for rect in rects {
                    if rect.sense.interactive() {
                        let (color, text) = if rect.sense.senses_click() && rect.sense.senses_drag()
                        {
                            (Color32::from_rgb(0x88, 0, 0x88), "click+drag")
                        } else if rect.sense.senses_click() {
                            (Color32::from_rgb(0x88, 0, 0), "click")
                        } else if rect.sense.senses_drag() {
                            (Color32::from_rgb(0, 0, 0x88), "drag")
                        } else {
                            // unreachable since we only show interactive
                            (Color32::from_rgb(0, 0, 0x88), "hover")
                        };
                        painter.debug_rect(rect.interact_rect, color, text);
                    }
                }
            }

            // Show the ones actually interacted with:
            {
                let interact_widgets = self.write(|ctx| ctx.viewport().interact_widgets.clone());
                let InteractionSnapshot {
                    clicked,
                    long_touched: _,
                    drag_started: _,
                    dragged,
                    drag_stopped: _,
                    contains_pointer,
                    hovered,
                } = interact_widgets;

                if true {
                    for &id in &contains_pointer {
                        paint_widget_id(id, "contains_pointer", Color32::BLUE);
                    }

                    let widget_rects = self.write(|w| w.viewport().this_pass.widgets.clone());

                    let mut contains_pointer: Vec<Id> = contains_pointer.iter().copied().collect();
                    contains_pointer.sort_by_key(|&id| {
                        widget_rects
                            .order(id)
                            .map(|(layer_id, order_in_layer)| (layer_id.order, order_in_layer))
                    });

                    let mut debug_text = "Widgets in order:\n".to_owned();
                    for id in contains_pointer {
                        let mut widget_text = format!("{id:?}");
                        if let Some(rect) = widget_rects.get(id) {
                            write!(
                                widget_text,
                                " {:?} {:?} {:?}",
                                rect.layer_id, rect.rect, rect.sense
                            )
                            .ok();
                        }
                        if let Some(info) = widget_rects.info(id) {
                            write!(widget_text, " {info:?}").ok();
                        }
                        writeln!(debug_text, "{widget_text}").ok();
                    }
                    self.debug_text(debug_text);
                }
                if true {
                    for widget in hovered {
                        paint_widget_id(widget, "hovered", Color32::WHITE);
                    }
                }
                if let Some(widget) = clicked {
                    paint_widget_id(widget, "clicked", Color32::RED);
                }
                if let Some(widget) = dragged {
                    paint_widget_id(widget, "dragged", Color32::GREEN);
                }
            }
        }

        if self.global_style().debug.show_widget_hits {
            let hits = self.write(|ctx| ctx.viewport().hits.clone());
            let WidgetHits {
                close,
                contains_pointer,
                click,
                drag,
            } = hits;

            if false {
                for widget in &close {
                    paint_widget(widget, "close", Color32::from_gray(70));
                }
            }
            if true {
                for widget in &contains_pointer {
                    paint_widget(widget, "contains_pointer", Color32::BLUE);
                }
            }
            if let Some(widget) = &click {
                paint_widget(widget, "click", Color32::RED);
            }
            if let Some(widget) = &drag {
                paint_widget(widget, "drag", Color32::GREEN);
            }
        }

        if self.global_style().debug.show_focused_widget
            && let Some(focused_id) = self.memory(|mem| mem.focused())
        {
            paint_widget_id(focused_id, "focused", Color32::PURPLE);
        }

        if let Some(debug_rect) = self.pass_state_mut(|fs| fs.debug_rect.take()) {
            debug_rect.paint(&self.debug_painter());
        }

        let num_multipass_in_row = self.viewport(|vp| vp.num_multipass_in_row);
        let cutoff = self
            .global_style()
            .debug
            .consecutive_multipass_warning_cutoff;
        if cutoff.is_some_and(|cutoff| cutoff <= num_multipass_in_row) {
            // If you see this message, it means we've been paying the cost of multi-pass for multiple frames in a row.
            // This is likely a bug. `request_discard` should only be called in rare situations, when some layout changes.

            let mut warning = format!(
                "egui PERF WARNING: request_discard has been called {num_multipass_in_row} frames in a row"
            );
            self.viewport(|vp| {
                for reason in &vp.output.request_discard_reasons {
                    write!(warning, "\n  {reason}").ok();
                }
            });

            self.debug_painter()
                .debug_text(Pos2::ZERO, Align2::LEFT_TOP, Color32::RED, warning);
        }
    }
}

impl ContextImpl {
    fn end_pass(&mut self) -> FullOutput {
        let ended_viewport_id = self.viewport_id();
        let viewport = self.viewports.entry(ended_viewport_id).or_default();
        let pixels_per_point = viewport.input.pixels_per_point;

        self.loaders.end_pass(viewport.repaint.cumulative_pass_nr);

        viewport.repaint.cumulative_pass_nr += 1;

        self.memory.end_pass(&viewport.this_pass.used_ids);

        if let Some(fonts) = self.fonts.as_mut() {
            let tex_mngr = &mut self.tex_manager.0.write();
            if let Some(font_image_delta) = fonts.font_image_delta() {
                // A partial font atlas update, e.g. a new glyph has been entered.
                tex_mngr.set(TextureId::default(), font_image_delta);
            }
        }

        // Inform the backend of all textures that have been updated (including font atlas).
        let textures_delta = self.tex_manager.0.write().take_delta();

        let mut platform_output: PlatformOutput = core::mem::take(&mut viewport.output);

        // This has to come after `Memory::end_pass`, which sorts the layers into their paint
        // order for this pass.
        platform_output.embedded_views = crate::embedded_view::outputs(
            &viewport.this_pass.embedded_views,
            &self.memory,
            &viewport.this_pass.widgets,
            &viewport.graphics,
            pixels_per_point,
        );

        if self.memory.should_interrupt_ime()
            && let Some(ime) = &mut platform_output.ime
        {
            ime.should_interrupt_composition = true;
        }

        {
            profiling::scope!("accesskit");
            let state = viewport.this_pass.accesskit_state.take();
            if let Some(state) = state {
                let root_id = crate::accesskit_root_id().accesskit_id();
                // A widget can have focus without a node, e.g. if it requested focus while invisible.
                // The fallback is skipped if its node has no role (a selection band that the
                // app labels through another widget).
                let fallback = state.focus_fallback.filter(|id| {
                    state
                        .nodes
                        .get(id)
                        .is_some_and(|node| node.role() != accesskit::Role::Unknown)
                });
                let focus_id = self
                    .memory
                    .focused()
                    .or(fallback)
                    .filter(|id| state.nodes.contains_key(id))
                    .map_or(root_id, |id| id.accesskit_id());
                // The `(id, node)` pairs of the coming `accesskit::TreeUpdate`:
                let mut nodes: Vec<(accesskit::NodeId, accesskit::Node)> = state
                    .nodes
                    .into_iter()
                    .map(|(id, node)| (id.accesskit_id(), node))
                    .collect();
                flatten_labelled_by(&mut nodes);
                platform_output.accesskit_update = Some(accesskit::TreeUpdate {
                    nodes,
                    tree: Some(accesskit::TreeInfo::new(root_id)),
                    tree_id: accesskit::TreeId::ROOT,
                    focus: focus_id,
                });
            }
        }

        let shapes = viewport
            .graphics
            .drain(self.memory.areas().order(), &self.memory.to_global);

        let mut repaint_needed = false;

        if self.memory.options.repaint_on_widget_change {
            profiling::scope!("compare-widget-rects");
            #[allow(clippy::allow_attributes, clippy::collapsible_if)] // false positive on wasm
            if viewport.prev_pass.widgets != viewport.this_pass.widgets {
                repaint_needed = true; // Some widget has moved
            }
        }

        #[cfg(debug_assertions)]
        let shapes = if self.memory.options.style().debug.warn_if_rect_changes_id {
            let mut shapes = shapes;
            warn_if_rect_changes_id(
                &mut shapes,
                &viewport.prev_pass.widgets,
                &viewport.this_pass.widgets,
                &viewport.this_pass.widget_id_change_warning_exclusions,
            );
            shapes
        } else {
            shapes
        };

        core::mem::swap(&mut viewport.prev_pass, &mut viewport.this_pass);

        if repaint_needed {
            self.request_repaint(ended_viewport_id, RepaintCause::new());
        }
        //  -------------------

        let all_viewport_ids = self.all_viewport_ids();

        self.last_viewport = ended_viewport_id;

        self.viewports.retain(|&id, viewport| {
            if id == ViewportId::ROOT {
                return true; // never remove the root
            }

            let parent = *self.viewport_parents.entry(id).or_default();

            if !all_viewport_ids.contains(&parent) {
                log::debug!(
                    "Removing viewport {:?} ({:?}): the parent is gone",
                    id,
                    viewport.builder.title
                );

                return false;
            }

            let is_our_child = parent == ended_viewport_id && id != ViewportId::ROOT;
            if is_our_child {
                if !viewport.used {
                    log::debug!(
                        "Removing viewport {:?} ({:?}): it was never used this pass",
                        id,
                        viewport.builder.title
                    );

                    return false; // Only keep children that have been updated this pass
                }

                viewport.used = false; // reset so we can check again next pass
            }

            true
        });

        // If we are an immediate viewport, this will resume the previous viewport.
        self.viewport_stack.pop();

        // The last viewport is not necessarily the root viewport,
        // just the top _immediate_ viewport.
        let is_last = self.viewport_stack.is_empty();

        let viewport_output = self
            .viewports
            .iter_mut()
            .map(|(&id, viewport)| {
                let parent = *self.viewport_parents.entry(id).or_default();
                let commands = if is_last {
                    // Let the primary immediate viewport handle the commands of its children too.
                    // This can make things easier for the backend, as otherwise we may get commands
                    // that affect a viewport while its egui logic is running.
                    core::mem::take(&mut viewport.commands)
                } else {
                    vec![]
                };

                (
                    id,
                    ViewportOutput {
                        parent,
                        class: viewport.class,
                        builder: viewport.builder.clone(),
                        viewport_ui_cb: viewport.viewport_ui_cb.clone(),
                        commands,
                        repaint_delay: viewport.repaint.repaint_delay,
                    },
                )
            })
            .collect();

        if is_last {
            // Remove dead viewports:
            self.viewports.retain(|id, _| all_viewport_ids.contains(id));
            debug_assert!(
                self.viewports.contains_key(&ViewportId::ROOT),
                "Bug in egui: we removed the root viewport"
            );
            self.viewport_parents
                .retain(|id, _| all_viewport_ids.contains(id));

            let live_viewport_keys: Vec<_> = self
                .viewports
                .keys()
                .map(|viewport_id| ViewportKey::new(viewport_id.0.value()))
                .collect();
            if let Some(fonts) = self.fonts.as_mut() {
                fonts.retain_galley_caches(|viewport_key| {
                    live_viewport_keys.contains(&viewport_key)
                });
            }
        } else {
            let viewport_id = self.viewport_id();
            self.memory.set_viewport_id(viewport_id);
        }

        platform_output.num_completed_passes += 1;

        FullOutput {
            platform_output,
            textures_delta,
            shapes,
            pixels_per_point,
            viewport_output,
        }
    }
}

impl Context {
    pub fn tessellate(
        &self,
        shapes: Vec<ClippedShape>,
        pixels_per_point: f32,
    ) -> Vec<ClippedPrimitive> {
        profiling::function_scope!();

        // A tempting optimization is to reuse the tessellation from last frame if the
        // shapes are the same, but just comparing the shapes takes about 50% of the time
        // it takes to tessellate them, so it is not a worth optimization.

        self.write(|ctx| {
            let tessellation_options = ctx.memory.options.tessellation_options;
            let texture_atlas = if let Some(fonts) = ctx.fonts.as_ref() {
                fonts.texture_atlas()
            } else {
                log::warn!("No font size matching {pixels_per_point} pixels per point found.");
                ctx.fonts
                    .iter()
                    .next()
                    .expect("No fonts loaded")
                    .texture_atlas()
            };

            let paint_stats = PaintStats::from_shapes(&shapes);
            let clipped_primitives = {
                profiling::scope!("tessellator::tessellate_shapes");
                tessellator::Tessellator::new(
                    pixels_per_point,
                    tessellation_options,
                    texture_atlas.resolution(),
                    texture_atlas.prepared_discs(),
                )
                .tessellate_shapes(shapes)
            };
            ctx.paint_stats = paint_stats.with_clipped_primitives(&clipped_primitives);
            clipped_primitives
        })
    }

    // ---------------------------------------------------------------------

    pub fn content_rect(&self) -> Rect {
        self.input(|i| i.content_rect()).round_ui()
    }

    pub fn viewport_rect(&self) -> Rect {
        self.input(|i| i.viewport_rect()).round_ui()
    }

    pub fn globally_used_rect(&self) -> Rect {
        self.write(|ctx| {
            let viewport = ctx.viewport();
            let root_ui_min_rect =
                (viewport.this_pass.root_ui_min_rect).or(viewport.prev_pass.root_ui_min_rect);

            let mut used = root_ui_min_rect.unwrap_or(Rect::NOTHING);
            for (_id, window) in ctx.memory.areas().visible_windows() {
                used |= window.rect();
            }
            used.round_ui()
        })
    }

    // ---------------------------------------------------------------------

    pub fn is_pointer_over_egui(&self) -> bool {
        let pointer_pos = self.input(|i| i.pointer.interact_pos());
        let Some(pointer_pos) = pointer_pos else {
            return false;
        };
        let Some(layer) = self.layer_id_at(pointer_pos) else {
            return false;
        };
        if layer.order == Order::Background {
            let root_ui_available_rect = self
                .pass_state(|state| state.root_ui_available_rect)
                .or_else(|| self.prev_pass_state(|state| state.root_ui_available_rect));

            if let Some(root_ui_available_rect) = root_ui_available_rect {
                // Modern `run_ui` code
                !root_ui_available_rect.contains(pointer_pos)
            } else {
                true // We shouldn't get here, but who knows
            }
        } else {
            true
        }
    }

    pub fn egui_wants_pointer_input(&self) -> bool {
        self.egui_is_using_pointer()
            || (self.is_pointer_over_egui() && !self.input(|i| i.pointer.any_down()))
    }

    pub fn egui_is_using_pointer(&self) -> bool {
        self.memory(|m| m.interaction().is_using_pointer())
    }

    pub fn egui_wants_keyboard_input(&self) -> bool {
        self.memory(|m| m.focused().is_some())
    }

    pub fn text_edit_focused(&self) -> bool {
        if let Some(id) = self.memory(|mem| mem.focused()) {
            crate::text_edit::TextEditState::load(self, id).is_some()
        } else {
            false
        }
    }

    pub fn highlight_widget(&self, id: Id) {
        self.pass_state_mut(|fs| fs.highlight_next_pass.insert(id));
    }

    pub fn any_popup_open(&self) -> bool {
        self.pass_state_mut(|fs| {
            fs.layers
                .values()
                .any(|layer| !layer.open_popups.is_empty())
        })
    }
}

// Ergonomic methods to forward some calls often used in 'if let' without holding the borrow
impl Context {
    #[inline(always)]
    pub fn pointer_latest_pos(&self) -> Option<Pos2> {
        self.input(|i| i.pointer.latest_pos())
    }

    #[inline(always)]
    pub fn pointer_hover_pos(&self) -> Option<Pos2> {
        self.input(|i| i.pointer.hover_pos())
    }

    #[inline(always)]
    pub fn pointer_interact_pos(&self) -> Option<Pos2> {
        self.input(|i| i.pointer.interact_pos())
    }

    pub fn multi_touch(&self) -> Option<MultiTouchInfo> {
        self.input(|i| i.multi_touch())
    }
}

impl Context {
    pub fn set_transform_layer(&self, layer_id: LayerId, transform: TSTransform) {
        self.memory_mut(|m| {
            if transform == TSTransform::IDENTITY {
                m.to_global.remove(&layer_id)
            } else {
                m.to_global.insert(layer_id, transform)
            }
        });
    }

    pub fn layer_transform_to_global(&self, layer_id: LayerId) -> Option<TSTransform> {
        self.memory(|m| m.to_global.get(&layer_id).copied())
    }

    pub fn layer_transform_from_global(&self, layer_id: LayerId) -> Option<TSTransform> {
        self.layer_transform_to_global(layer_id)
            .map(|t| t.inverse())
    }

    pub fn transform_layer_shapes(&self, layer_id: LayerId, transform: TSTransform) {
        if transform != TSTransform::IDENTITY {
            self.graphics_mut(|g| g.entry(layer_id).transform(transform));
        }
    }

    pub fn transform_layer_shapes_after_rounding(&self, layer_id: LayerId, transform: TSTransform) {
        if transform != TSTransform::IDENTITY {
            self.graphics_mut(|g| g.entry(layer_id).transform_after_rounding(transform));
        }
    }

    pub fn layer_id_at(&self, pos: Pos2) -> Option<LayerId> {
        self.memory(|mem| mem.layer_id_at(pos))
    }

    pub fn move_to_top(&self, layer_id: LayerId) {
        self.memory_mut(|mem| mem.areas_mut().move_to_top(layer_id));
    }

    pub fn set_sublayer(&self, parent: LayerId, child: LayerId) {
        self.memory_mut(|mem| mem.areas_mut().set_sublayer(parent, child));
    }

    pub fn top_layer_id(&self) -> Option<LayerId> {
        self.memory(|mem| mem.areas().top_layer_id(Order::Middle))
    }

    pub fn rect_contains_pointer(&self, layer_id: LayerId, rect: Rect) -> bool {
        let rect = if let Some(to_global) = self.layer_transform_to_global(layer_id) {
            to_global * rect
        } else {
            rect
        };
        if !rect.is_positive() {
            return false;
        }

        let pointer_pos = self.input(|i| i.pointer.interact_pos());
        let Some(pointer_pos) = pointer_pos else {
            return false;
        };

        if !rect.contains(pointer_pos) {
            return false;
        }

        if self.layer_id_at(pointer_pos) != Some(layer_id) {
            return false;
        }

        true
    }

    // ---------------------------------------------------------------------

    #[cfg(debug_assertions)]
    pub fn debug_on_hover(&self) -> bool {
        self.options(|opt| opt.style().debug.debug_on_hover)
    }

    #[cfg(debug_assertions)]
    pub fn set_debug_on_hover(&self, debug_on_hover: bool) {
        self.all_styles_mut(|style| style.debug.debug_on_hover = debug_on_hover);
    }
}

impl Context {
    #[track_caller] // To track repaint cause
    pub fn animate_bool(&self, id: Id, value: bool) -> f32 {
        let animation_time = self.global_style().animation_time;
        self.animate_bool_with_time_and_easing(id, value, animation_time, emath::easing::linear)
    }

    #[track_caller] // To track repaint cause
    pub fn animate_bool_responsive(&self, id: Id, value: bool) -> f32 {
        self.animate_bool_with_easing(id, value, emath::easing::cubic_out)
    }

    #[track_caller] // To track repaint cause
    pub fn animate_bool_with_easing(&self, id: Id, value: bool, easing: fn(f32) -> f32) -> f32 {
        let animation_time = self.global_style().animation_time;
        self.animate_bool_with_time_and_easing(id, value, animation_time, easing)
    }

    #[track_caller] // To track repaint cause
    pub fn animate_bool_with_time(&self, id: Id, target_value: bool, animation_time: f32) -> f32 {
        self.animate_bool_with_time_and_easing(
            id,
            target_value,
            animation_time,
            emath::easing::linear,
        )
    }

    #[track_caller] // To track repaint cause
    pub fn animate_bool_with_time_and_easing(
        &self,
        id: Id,
        target_value: bool,
        animation_time: f32,
        easing: fn(f32) -> f32,
    ) -> f32 {
        let animated_value = self.write(|ctx| {
            ctx.animation_manager.animate_bool(
                &ctx.viewports.entry(ctx.viewport_id()).or_default().input,
                animation_time,
                id,
                target_value,
            )
        });

        let animation_in_progress = 0.0 < animated_value && animated_value < 1.0;
        if animation_in_progress {
            self.request_repaint();
        }

        if target_value {
            easing(animated_value)
        } else {
            1.0 - easing(1.0 - animated_value)
        }
    }

    #[track_caller] // To track repaint cause
    pub fn animate_value_with_time(&self, id: Id, target_value: f32, animation_time: f32) -> f32 {
        let animated_value = self.write(|ctx| {
            ctx.animation_manager.animate_value(
                &ctx.viewports.entry(ctx.viewport_id()).or_default().input,
                animation_time,
                id,
                target_value,
            )
        });
        let animation_in_progress = animated_value != target_value;
        if animation_in_progress {
            self.request_repaint();
        }

        animated_value
    }

    pub fn clear_animations(&self) {
        self.write(|ctx| ctx.animation_manager = Default::default());
    }
}

impl Context {
    pub fn settings_ui(&self, ui: &mut Ui) {
        let prev_options = self.options(|o| o.clone());
        let mut options = prev_options.clone();

        ui.collapsing("🔠 Font tweak", |ui| {
            self.fonts_tweak_ui(ui);
        });

        options.ui(ui);

        if options != prev_options {
            self.options_mut(move |o| *o = options);
        }
    }

    fn fonts_tweak_ui(&self, ui: &mut Ui) {
        let mut font_definitions = self.write(|ctx| ctx.font_definitions.clone());
        let mut changed = false;

        for (name, data) in &mut font_definitions.font_data {
            ui.collapsing(name, |ui| {
                let mut tweak = data.tweak.clone();
                let axes = data.variation_axes();
                if crate::style::font_tweak_ui(ui, &mut tweak, &axes).changed() {
                    Arc::make_mut(data).tweak = tweak;
                    changed = true;
                }
            });
        }

        if changed {
            self.set_fonts(font_definitions);
        }
    }

    pub fn inspection_ui(&self, ui: &mut Ui) {
        use crate::containers::CollapsingHeader;

        crate::Grid::new("egui-inspection-grid")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Total ui frames:");
                ui.monospace(ui.ctx().cumulative_frame_nr().to_string());
                ui.end_row();

                ui.label("Total ui passes:");
                ui.monospace(ui.ctx().cumulative_pass_nr().to_string());
                ui.end_row();

                ui.label("Is using pointer")
                    .on_hover_text("Is egui currently using the pointer actively (e.g. dragging a slider)?");
                ui.monospace(self.egui_is_using_pointer().to_string());
                ui.end_row();

                ui.label("Wants pointer input")
                    .on_hover_text("Is egui currently interested in the location of the pointer (either because it is in use, or because it is hovering over a window).");
                ui.monospace(self.egui_wants_pointer_input().to_string());
                ui.end_row();

                ui.label("Wants keyboard input").on_hover_text("Is egui currently listening for text input?");
                ui.monospace(self.egui_wants_keyboard_input().to_string());
                ui.end_row();

                ui.label("Keyboard focus widget").on_hover_text("Is egui currently listening for text input?");
                ui.monospace(self.memory(|m| m.focused())
                    .as_ref()
                    .map(Id::short_debug_format)
                    .unwrap_or_default());
                ui.end_row();

                let pointer_pos = self
                    .pointer_hover_pos()
                    .map_or_else(String::new, |pos| format!("{pos:?}"));
                ui.label("Pointer pos");
                ui.monospace(pointer_pos);
                ui.end_row();

                let top_layer = self
                    .pointer_hover_pos()
                    .and_then(|pos| self.layer_id_at(pos))
                    .map_or_else(String::new, |layer| layer.short_debug_format());
                ui.label("Top layer under mouse");
                ui.monospace(top_layer);
                ui.end_row();
            });

        ui.add_space(16.0);

        ui.label(format!(
            "There are {} text galleys in the layout cache",
            self.fonts(|f| f.num_galleys_in_cache())
        ))
        .on_hover_text("This is approximately the number of text strings on screen");
        ui.add_space(16.0);

        CollapsingHeader::new("🔃 Repaint Causes")
            .default_open(false)
            .show(ui, |ui| {
                ui.set_min_height(120.0);
                ui.label("What caused egui to repaint:");
                ui.add_space(8.0);
                let causes = ui.ctx().repaint_causes();
                for cause in causes {
                    ui.label(cause.to_string());
                }
            });

        CollapsingHeader::new("📥 Input")
            .default_open(false)
            .show(ui, |ui| {
                let input = ui.input(|i| i.clone());
                input.ui(ui);
            });

        CollapsingHeader::new("📊 Paint stats")
            .default_open(false)
            .show(ui, |ui| {
                let paint_stats = self.read(|ctx| ctx.paint_stats);
                paint_stats.ui(ui);
            });

        CollapsingHeader::new("🖼️ Textures")
            .default_open(false)
            .show(ui, |ui| {
                self.texture_ui(ui);
            });

        CollapsingHeader::new("🖼️ Image loaders")
            .default_open(false)
            .show(ui, |ui| {
                self.loaders_ui(ui);
            });

        CollapsingHeader::new("🔠 Font texture")
            .default_open(false)
            .show(ui, |ui| {
                let font_image_size = self.fonts(|f| f.font_image_resolution());
                crate::introspection::font_texture_ui(ui, font_image_size);
            });

        CollapsingHeader::new("Label text selection state")
            .default_open(false)
            .show(ui, |ui| {
                ui.label(format!(
                    "{:#?}",
                    *ui.ctx()
                        .plugin::<crate::text_selection::LabelSelectionState>()
                        .lock()
                ));
            });

        CollapsingHeader::new("Interaction")
            .default_open(false)
            .show(ui, |ui| {
                let interact_widgets = self.write(|ctx| ctx.viewport().interact_widgets.clone());
                interact_widgets.ui(ui);
            });
    }

    pub fn texture_ui(&self, ui: &mut crate::Ui) {
        let tex_mngr = self.tex_manager();
        let tex_mngr = tex_mngr.read();

        let mut textures: Vec<_> = tex_mngr.allocated().collect();
        textures.sort_by_key(|(id, _)| *id);

        let mut bytes = 0;
        for (_, tex) in &textures {
            bytes += tex.bytes_used();
        }

        ui.label(format!(
            "{} allocated texture(s), using {:.1} MB",
            textures.len(),
            bytes as f64 * 1e-6
        ));
        let max_preview_size = vec2(48.0, 32.0);

        let pixels_per_point = self.pixels_per_point();

        ui.group(|ui| {
            ScrollArea::vertical()
                .max_height(300.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.style_mut().override_text_style = Some(TextStyle::Monospace);
                    Grid::new("textures")
                        .num_columns(4)
                        .cell_margin([8, 2])
                        .min_row_height(max_preview_size.y)
                        .show(ui, |ui| {
                            for (&texture_id, meta) in textures {
                                let [w, h] = meta.resolution;
                                let point_size = vec2(w as f32, h as f32) / pixels_per_point;

                                let mut size = point_size;
                                size *= (max_preview_size.x / size.x).min(1.0);
                                size *= (max_preview_size.y / size.y).min(1.0);
                                ui.image(SizedTexture::new(texture_id, size))
                                    .on_hover_ui(|ui| {
                                        // show larger on hover
                                        let max_size = 0.5 * ui.ctx().content_rect().size();
                                        let mut size = point_size;
                                        size *= max_size.x / size.x.max(max_size.x);
                                        size *= max_size.y / size.y.max(max_size.y);
                                        ui.image(SizedTexture::new(texture_id, size));
                                    });

                                ui.label(format!("{w} x {h}"));
                                ui.label(format!("{:.3} MB", meta.bytes_used() as f64 * 1e-6));
                                ui.label(format!("{:?}", meta.name));
                                ui.end_row();
                            }
                        });
                });
        });
    }

    pub fn loaders_ui(&self, ui: &mut crate::Ui) {
        struct LoaderInfo {
            id: String,
            byte_size: usize,
        }

        let mut byte_loaders = vec![];
        let mut image_loaders = vec![];
        let mut texture_loaders = vec![];

        {
            let loaders = self.loaders();
            let Loaders {
                include: _,
                bytes,
                image,
                texture,
            } = loaders.as_ref();

            for loader in bytes.lock().iter() {
                byte_loaders.push(LoaderInfo {
                    id: loader.id().to_owned(),
                    byte_size: loader.byte_size(),
                });
            }
            for loader in image.lock().iter() {
                image_loaders.push(LoaderInfo {
                    id: loader.id().to_owned(),
                    byte_size: loader.byte_size(),
                });
            }
            for loader in texture.lock().iter() {
                texture_loaders.push(LoaderInfo {
                    id: loader.id().to_owned(),
                    byte_size: loader.byte_size(),
                });
            }
        }

        fn loaders_ui(ui: &mut crate::Ui, title: &str, loaders: &[LoaderInfo]) {
            let heading = format!("{} {title} loaders", loaders.len());
            crate::CollapsingHeader::new(heading)
                .default_open(true)
                .show(ui, |ui| {
                    Grid::new("loaders").num_columns(2).show(ui, |ui| {
                        ui.label("ID");
                        ui.label("Size");
                        ui.end_row();

                        for loader in loaders {
                            ui.label(&loader.id);
                            ui.label(format!("{:.3} MB", loader.byte_size as f64 * 1e-6));
                            ui.end_row();
                        }
                    });
                });
        }

        loaders_ui(ui, "byte", &byte_loaders);
        loaders_ui(ui, "image", &image_loaders);
        loaders_ui(ui, "texture", &texture_loaders);
    }

    pub fn memory_ui(&self, ui: &mut crate::Ui) {
        if ui
            .button("Reset all")
            .on_hover_text("Reset all egui state")
            .clicked()
        {
            self.memory_mut(|mem| *mem = Default::default());
        }

        let (num_state, num_serialized) = self.data(|d| (d.len(), d.count_serialized()));
        ui.label(format!(
            "{num_state} widget states stored (of which {num_serialized} are serialized)."
        ));

        ui.horizontal(|ui| {
            ui.label(format!(
                "{} areas (panels, windows, popups, …)",
                self.memory(|mem| mem.areas().count())
            ));
            if ui.button("Reset").clicked() {
                self.memory_mut(|mem| *mem.areas_mut() = Default::default());
            }
        });
        ui.indent("layers", |ui| {
            ui.label("Layers, ordered back to front.");
            let layers_ids: Vec<LayerId> = self.memory(|mem| mem.areas().order().to_vec());
            for layer_id in layers_ids {
                if let Some(area) = AreaState::load(self, layer_id.id) {
                    let is_visible = self.memory(|mem| mem.areas().is_visible(&layer_id));
                    if !is_visible {
                        continue;
                    }
                    let text = format!("{} - {:?}", layer_id.short_debug_format(), area.rect());
                    // TODO(emilk): `Sense::hover_highlight()`
                    let response =
                        ui.add(Label::new(RichText::new(text).monospace()).sense(Sense::click()));
                    if response.hovered() && is_visible {
                        ui.debug_painter().debug_rect(area.rect(), Color32::RED, "");
                    }
                } else {
                    ui.monospace(layer_id.short_debug_format());
                }
            }
        });

        ui.horizontal(|ui| {
            ui.label(format!(
                "{} collapsing headers",
                self.data(|d| d.count::<containers::collapsing_header::InnerState>())
            ));
            if ui.button("Reset").clicked() {
                self.data_mut(|d| d.remove_by_type::<containers::collapsing_header::InnerState>());
            }
        });

        ui.horizontal(|ui| {
            ui.label(format!(
                "{} scroll areas",
                self.data(|d| d.count::<scroll_area::State>())
            ));
            if ui.button("Reset").clicked() {
                self.data_mut(|d| d.remove_by_type::<scroll_area::State>());
            }
        });

        ui.horizontal(|ui| {
            ui.label(format!(
                "{} resize areas",
                self.data(|d| d.count::<resize::State>())
            ));
            if ui.button("Reset").clicked() {
                self.data_mut(|d| d.remove_by_type::<resize::State>());
            }
        });

        ui.shrink_width_to_current(); // don't let the text below grow this window wider
        ui.label("NOTE: the position of this window cannot be reset from within itself.");

        ui.collapsing("Interaction", |ui| {
            let interaction = self.memory(|mem| mem.interaction().clone());
            interaction.ui(ui);
        });
    }
}

impl Context {
    pub fn style_ui(&self, ui: &mut Ui, theme: Theme) {
        let mut style: Style = (*self.style_of(theme)).clone();
        style.ui(ui);
        self.set_style_of(theme, style);
    }
}

impl Context {
    // TODO(emilk): consider making both read-only and read-write versions
    pub fn accesskit_node_builder<R>(
        &self,
        id: Id,
        writer: impl FnOnce(&mut accesskit::Node) -> R,
    ) -> Option<R> {
        self.write(|ctx| ctx.accesskit_node_builder(id).map(writer))
    }

    pub fn has_accesskit_node(&self, id: Id) -> bool {
        self.write(|ctx| {
            ctx.viewport()
                .this_pass
                .accesskit_state
                .as_ref()
                .is_some_and(|state| state.nodes.contains_key(&id))
        })
    }

    pub fn set_accesskit_focus_fallback(&self, id: Id) {
        self.write(|ctx| {
            if let Some(state) = ctx.viewport().this_pass.accesskit_state.as_mut() {
                state.focus_fallback = Some(id);
            }
        });
    }

    pub fn register_accesskit_parent(&self, id: Id, parent_id: Id) {
        self.write(|ctx| {
            if let Some(state) = ctx.viewport().this_pass.accesskit_state.as_mut() {
                state.parent_map.insert(id, parent_id);
            }
        });
    }

    pub fn enable_accesskit(&self) {
        self.write(|ctx| ctx.is_accesskit_enabled = true);
    }

    pub fn disable_accesskit(&self) {
        self.write(|ctx| ctx.is_accesskit_enabled = false);
    }
}

impl Context {
    pub fn include_bytes(&self, uri: impl Into<Cow<'static, str>>, bytes: impl Into<Bytes>) {
        self.loaders().include.insert(uri, bytes);
    }

    pub fn is_loader_installed(&self, id: &str) -> bool {
        let loaders = self.loaders();

        loaders.bytes.lock().iter().any(|l| l.id() == id)
            || loaders.image.lock().iter().any(|l| l.id() == id)
            || loaders.texture.lock().iter().any(|l| l.id() == id)
    }

    pub fn add_bytes_loader(&self, loader: Arc<dyn load::BytesLoader + Send + Sync + 'static>) {
        self.loaders().bytes.lock().push(loader);
    }

    pub fn add_image_loader(&self, loader: Arc<dyn load::ImageLoader + Send + Sync + 'static>) {
        self.loaders().image.lock().push(loader);
    }

    pub fn add_texture_loader(&self, loader: Arc<dyn load::TextureLoader + Send + Sync + 'static>) {
        self.loaders().texture.lock().push(loader);
    }

    pub fn forget_image(&self, uri: &str) {
        use load::BytesLoader as _;

        profiling::function_scope!();

        let loaders = self.loaders();

        loaders.include.forget(uri);
        for loader in loaders.bytes.lock().iter() {
            loader.forget(uri);
        }
        for loader in loaders.image.lock().iter() {
            loader.forget(uri);
        }
        for loader in loaders.texture.lock().iter() {
            loader.forget(uri);
        }
    }

    pub fn forget_all_images(&self) {
        use load::BytesLoader as _;

        profiling::function_scope!();

        let loaders = self.loaders();

        loaders.include.forget_all();
        for loader in loaders.bytes.lock().iter() {
            loader.forget_all();
        }
        for loader in loaders.image.lock().iter() {
            loader.forget_all();
        }
        for loader in loaders.texture.lock().iter() {
            loader.forget_all();
        }
    }

    pub fn try_load_bytes(&self, uri: &str) -> load::BytesLoadResult {
        profiling::function_scope!(uri);

        let loaders = self.loaders();
        let bytes_loaders = loaders.bytes.lock();

        // Try most recently added loaders first (hence `.rev()`)
        for loader in bytes_loaders.iter().rev() {
            let result = loader.load(self, uri);
            match result {
                Err(load::LoadError::NotSupported) => {}
                _ => return result,
            }
        }

        Err(load::LoadError::NoMatchingBytesLoader)
    }

    pub fn try_load_image(&self, uri: &str, size_hint: load::SizeHint) -> load::ImageLoadResult {
        profiling::function_scope!(uri);

        let loaders = self.loaders();
        let image_loaders = loaders.image.lock();
        if image_loaders.is_empty() {
            return Err(load::LoadError::NoImageLoaders);
        }

        let mut format = None;

        // Try most recently added loaders first (hence `.rev()`)
        for loader in image_loaders.iter().rev() {
            match loader.load(self, uri, size_hint) {
                Err(load::LoadError::NotSupported) => {}
                Err(load::LoadError::FormatNotSupported { detected_format }) => {
                    format = format.or(detected_format);
                }
                result => return result,
            }
        }

        Err(load::LoadError::NoMatchingImageLoader {
            detected_format: format,
        })
    }

    pub fn try_load_texture(
        &self,
        uri: &str,
        texture_options: TextureOptions,
        size_hint: load::SizeHint,
    ) -> load::TextureLoadResult {
        profiling::function_scope!(uri);

        let loaders = self.loaders();
        let texture_loaders = loaders.texture.lock();

        // Try most recently added loaders first (hence `.rev()`)
        for loader in texture_loaders.iter().rev() {
            match loader.load(self, uri, texture_options, size_hint) {
                Err(load::LoadError::NotSupported) => {}
                result => return result,
            }
        }

        Err(load::LoadError::NoMatchingTextureLoader)
    }

    pub fn loaders(&self) -> Arc<Loaders> {
        self.read(|this| Arc::clone(&this.loaders))
    }

    pub fn has_pending_images(&self) -> bool {
        self.read(|this| {
            this.loaders.image.lock().iter().any(|i| i.has_pending())
                || this.loaders.bytes.lock().iter().any(|i| i.has_pending())
        })
    }
}

impl Context {
    pub fn viewport_id(&self) -> ViewportId {
        self.read(|ctx| ctx.viewport_id())
    }

    pub fn parent_viewport_id(&self) -> ViewportId {
        self.read(|ctx| ctx.parent_viewport_id())
    }

    pub fn viewport<R>(&self, reader: impl FnOnce(&ViewportState) -> R) -> R {
        self.write(|ctx| reader(ctx.viewport()))
    }

    pub fn viewport_for<R>(
        &self,
        viewport_id: ViewportId,
        reader: impl FnOnce(&ViewportState) -> R,
    ) -> R {
        self.write(|ctx| reader(ctx.viewport_for(viewport_id)))
    }

    pub fn set_immediate_viewport_renderer(
        callback: impl for<'a> Fn(&Self, ImmediateViewport<'a>) + 'static,
    ) {
        let callback = Box::new(callback);
        IMMEDIATE_VIEWPORT_RENDERER.with(|render_sync| {
            render_sync.replace(Some(callback));
        });
    }

    pub fn embed_viewports(&self) -> bool {
        self.read(|ctx| ctx.embed_viewports)
    }

    pub fn set_embed_viewports(&self, value: bool) {
        self.write(|ctx| ctx.embed_viewports = value);
    }

    pub fn send_viewport_cmd(&self, command: ViewportCommand) {
        self.send_viewport_cmd_to(self.viewport_id(), command);
    }

    pub fn request_screenshot(
        &self,
        callback: impl FnOnce(Arc<crate::ColorImage>) + Send + 'static,
    ) {
        self.send_viewport_cmd(ViewportCommand::Screenshot(crate::ScreenshotCallback::new(
            callback,
        )));
    }

    pub fn send_viewport_cmd_to(&self, id: ViewportId, command: ViewportCommand) {
        self.request_repaint_of(id);

        if command.requires_parent_repaint() {
            self.request_repaint_of(self.parent_viewport_id());
        }

        self.write(|ctx| ctx.viewport_for(id).commands.push(command));
    }

    pub fn show_viewport_deferred(
        &self,
        new_viewport_id: ViewportId,
        viewport_builder: ViewportBuilder,
        viewport_ui_cb: impl Fn(&mut Ui, ViewportClass) + Send + Sync + 'static,
    ) {
        profiling::function_scope!();

        if self.embed_viewports() {
            crate::Window::from_viewport(new_viewport_id, viewport_builder).show(self, |ui| {
                viewport_ui_cb(ui, ViewportClass::EmbeddedWindow);
            });
        } else {
            self.write(|ctx| {
                ctx.viewport_parents
                    .insert(new_viewport_id, ctx.viewport_id());

                let viewport = ctx.viewports.entry(new_viewport_id).or_default();
                viewport.class = ViewportClass::Deferred;
                viewport.builder = viewport_builder;
                viewport.used = true;
                viewport.viewport_ui_cb = Some(Arc::new(move |ui| {
                    (viewport_ui_cb)(ui, ViewportClass::Deferred);
                }));
            });
        }
    }

    pub fn show_viewport_immediate<T>(
        &self,
        new_viewport_id: ViewportId,
        builder: ViewportBuilder,
        mut viewport_ui_cb: impl FnMut(&mut Ui, ViewportClass) -> T,
    ) -> T {
        profiling::function_scope!();

        if self.embed_viewports() {
            return self.show_embedded_viewport(new_viewport_id, builder, |ui| {
                viewport_ui_cb(ui, ViewportClass::EmbeddedWindow)
            });
        }

        IMMEDIATE_VIEWPORT_RENDERER.with(|immediate_viewport_renderer| {
            let immediate_viewport_renderer = immediate_viewport_renderer.borrow();
            let Some(immediate_viewport_renderer) = immediate_viewport_renderer.as_ref() else {
                // This egui backend does not support multiple viewports.
                return self.show_embedded_viewport(new_viewport_id, builder, |ui| {
                    viewport_ui_cb(ui, ViewportClass::EmbeddedWindow)
                });
            };

            let ids = self.write(|ctx| {
                let parent_viewport_id = ctx.viewport_id();

                ctx.viewport_parents
                    .insert(new_viewport_id, parent_viewport_id);

                let viewport = ctx.viewports.entry(new_viewport_id).or_default();
                viewport.builder = builder.clone();
                viewport.used = true;
                viewport.viewport_ui_cb = None; // it is immediate

                ViewportIdPair::from_self_and_parent(new_viewport_id, parent_viewport_id)
            });

            let mut out = None;
            {
                let out = &mut out;

                let viewport = ImmediateViewport {
                    ids,
                    builder,
                    viewport_ui_cb: Box::new(move |ui| {
                        *out = Some((viewport_ui_cb)(ui, ViewportClass::Immediate));
                    }),
                };

                immediate_viewport_renderer(self, viewport);
            }

            out.expect(
                "egui backend is implemented incorrectly - the user callback was never called",
            )
        })
    }

    fn show_embedded_viewport<T>(
        &self,
        new_viewport_id: ViewportId,
        builder: ViewportBuilder,
        viewport_ui_cb: impl FnOnce(&mut Ui) -> T,
    ) -> T {
        crate::Window::from_viewport(new_viewport_id, builder)
            .collapsible(false)
            .show(self, |ui| viewport_ui_cb(ui))
            .unwrap_or_else(|| panic!("Window did not show"))
            .inner
            .unwrap_or_else(|| panic!("Window was collapsed"))
    }
}

impl Context {
    pub fn interaction_snapshot<R>(&self, reader: impl FnOnce(&InteractionSnapshot) -> R) -> R {
        self.write(|w| reader(&w.viewport().interact_widgets))
    }

    pub fn dragged_id(&self) -> Option<Id> {
        self.interaction_snapshot(|i| i.dragged)
    }

    pub fn is_being_dragged(&self, id: Id) -> bool {
        self.dragged_id() == Some(id)
    }

    pub fn drag_started_id(&self) -> Option<Id> {
        self.interaction_snapshot(|i| i.drag_started)
    }

    pub fn drag_stopped_id(&self) -> Option<Id> {
        self.interaction_snapshot(|i| i.drag_stopped)
    }

    pub fn set_dragged_id(&self, id: Id) {
        self.write(|ctx| {
            let vp = ctx.viewport();
            let i = &mut vp.interact_widgets;
            if i.dragged != Some(id) {
                i.drag_stopped = i.dragged.or(i.drag_stopped);
                i.dragged = Some(id);
                i.drag_started = Some(id);
            }

            ctx.memory.interaction_mut().potential_drag_id = Some(id);
        });
    }

    pub fn stop_dragging(&self) {
        self.write(|ctx| {
            let vp = ctx.viewport();
            let i = &mut vp.interact_widgets;
            if i.dragged.is_some() {
                i.drag_stopped = i.dragged;
                i.dragged = None;
            }

            ctx.memory.interaction_mut().potential_drag_id = None;
        });
    }

    #[inline(always)]
    pub fn dragging_something_else(&self, not_this: Id) -> bool {
        let dragged = self.dragged_id();
        dragged.is_some() && dragged != Some(not_this)
    }
}

// Compile-time check that `Context` is `Send + Sync` on every target.
// Deliberately not a `#[test]`: tests never run on wasm, but `cargo check` does.
const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Context>();
};

#[cfg(debug_assertions)]
fn warn_if_rect_changes_id(
    out_shapes: &mut Vec<ClippedShape>,
    prev_widgets: &crate::WidgetRects,
    new_widgets: &crate::WidgetRects,
    exclusions: &[Rect],
) {
    profiling::function_scope!();

    use alloc::collections::BTreeMap;

    #[derive(Clone, Copy, PartialEq, Eq)]
    struct OrderedRect(Rect);

    impl PartialOrd for OrderedRect {
        fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
            Some(self.cmp(other))
        }
    }

    impl Ord for OrderedRect {
        fn cmp(&self, other: &Self) -> core::cmp::Ordering {
            let lhs = self.0;
            let rhs = other.0;
            lhs.min
                .x
                .to_bits()
                .cmp(&rhs.min.x.to_bits())
                .then(lhs.min.y.to_bits().cmp(&rhs.min.y.to_bits()))
                .then(lhs.max.x.to_bits().cmp(&rhs.max.x.to_bits()))
                .then(lhs.max.y.to_bits().cmp(&rhs.max.y.to_bits()))
        }
    }

    fn create_lookup<'a>(
        widgets: impl Iterator<Item = &'a WidgetRect>,
    ) -> BTreeMap<OrderedRect, Vec<&'a WidgetRect>> {
        let mut lookup: BTreeMap<OrderedRect, Vec<&'a WidgetRect>> = BTreeMap::default();
        for w in widgets {
            lookup.entry(OrderedRect(w.rect)).or_default().push(w);
        }
        lookup
    }

    for (layer_id, new_layer_widgets) in new_widgets.layers() {
        let prev = create_lookup(prev_widgets.get_layer(*layer_id));
        let new = create_lookup(new_layer_widgets.iter());

        for (hashable_rect, new_at_rect) in &new {
            let rect = new_at_rect[0].rect;
            if exclusions
                .iter()
                .any(|exclusion| exclusion.contains_rect(rect))
            {
                continue;
            }

            let Some(prev_at_rect) = prev.get(hashable_rect) else {
                continue; // this rect did not exist in the previous pass
            };

            if prev_at_rect
                .iter()
                .any(|w| new_at_rect.iter().any(|nw| nw.id == w.id))
            {
                continue; // at least one id stayed the same, so this is not an id change
            }

            // Only warn if at least one of the previous ids is gone from this layer entirely.
            // If they all still exist (just at a different rect), then the rect match
            // is just a coincidence caused by widgets shifting (e.g. a window being dragged).
            if prev_at_rect.iter().all(|w| new_widgets.contains(w.id)) {
                continue;
            }

            // If a new id at this rect existed elsewhere in the previous pass, and its previous
            // rect is now empty, then a widget genuinely moved into a vacated position.
            //
            // We deliberately do NOT skip when the previous rect of that widget is still occupied
            // (by some other id). That is the signature of an automatic id shift (#8092, #8084):
            // one extra auto id is consumed, so every following widget keeps its rect but takes
            // the id of its next sibling. Each new id "existed elsewhere last pass", but every
            // old rect is still filled, so nothing actually moved.
            let moved_into_vacated_rect = new_at_rect.iter().any(|w| {
                prev_widgets.get(w.id).is_some_and(|prev_w| {
                    prev_w.layer_id != *layer_id || !new.contains_key(&OrderedRect(prev_w.rect))
                })
            });
            if moved_into_vacated_rect {
                continue;
            }

            // Only warn if at least one widget has the same parent_id in both frames.
            // If all parent_ids changed too, this is a cascading id shift, not a widget bug.
            if !prev_at_rect
                .iter()
                .any(|pw| new_at_rect.iter().any(|nw| nw.parent_id == pw.parent_id))
            {
                continue;
            }

            log::warn!(
                "Widget rect {rect:?} changed id between passes: prev ids: {:?}, new ids: {:?}",
                prev_at_rect
                    .iter()
                    .map(|w| w.id.short_debug_format())
                    .collect::<Vec<_>>(),
                new_at_rect
                    .iter()
                    .map(|w| w.id.short_debug_format())
                    .collect::<Vec<_>>(),
            );
            out_shapes.push(ClippedShape::new(
                Rect::EVERYTHING,
                epaint::Shape::rect_stroke(rect, 0, (2.0, Color32::RED), StrokeKind::Outside),
            ));
        }
    }
}

fn is_accesskit_visible(widgets: &crate::WidgetRects, parent_map: &IdMap<Id>, mut id: Id) -> bool {
    loop {
        if let Some(widget) = widgets.get(id) {
            return widget.visible;
        }
        match parent_map.get(&id) {
            Some(parent_id) => id = *parent_id,
            None => return true,
        }
    }
}

fn flatten_labelled_by(nodes: &mut [(accesskit::NodeId, accesskit::Node)]) {
    profiling::function_scope!();

    let index: std::collections::HashMap<accesskit::NodeId, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (*id, i))
        .collect();
    let get = |id: &accesskit::NodeId| index.get(id).map(|i| &nodes[*i].1);

    fn is_link(node: &accesskit::Node) -> bool {
        node.label().is_none() && !node.labelled_by().is_empty()
    }

    let mut flattened: Vec<(usize, Vec<accesskit::NodeId>)> = Vec::new();

    for (i, (id, node)) in nodes.iter().enumerate() {
        let has_chain = node
            .labelled_by()
            .iter()
            .any(|target| get(target).is_some_and(is_link));
        if !has_chain {
            continue;
        }

        let mut resolved = Vec::new();
        let mut visited = vec![*id];
        let mut stack: Vec<accesskit::NodeId> = node.labelled_by().iter().rev().copied().collect();
        while let Some(target) = stack.pop() {
            if visited.contains(&target) {
                continue; // A cycle names nothing.
            }
            visited.push(target);
            match get(&target) {
                Some(link) if is_link(link) => {
                    stack.extend(link.labelled_by().iter().rev().copied());
                }
                _ => resolved.push(target),
            }
        }
        flattened.push((i, resolved));
    }

    for (i, labelled_by) in flattened {
        nodes[i].1.set_labelled_by(labelled_by);
    }
}

#[cfg(test)]
mod test {
    use crate::{FontDefinitions, Panel};

    use super::Context;

    #[cfg(debug_assertions)]
    #[test]
    fn rect_id_change_ignores_widget_moving_into_vacated_rect() {
        use crate::{Id, InteractOptions, LayerId, Rect, Sense, WidgetRect, WidgetRects, pos2};

        let layer_id = LayerId::background();
        let parent_id = Id::unique("parent");
        let vacated_rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 10.0));
        let previous_rect = vacated_rect.translate((0.0, -10.0).into());
        let old_id = Id::unique("removed");
        let moved_id = Id::unique("moved");

        let widget = |id, rect| WidgetRect {
            id,
            parent_id,
            layer_id,
            rect,
            interact_rect: rect,
            sense: Sense::hover(),
            enabled: true,
            visible: true,
        };

        let mut previous = WidgetRects::default();
        previous.insert(
            layer_id,
            widget(old_id, vacated_rect),
            InteractOptions::default(),
        );
        previous.insert(
            layer_id,
            widget(moved_id, previous_rect),
            InteractOptions::default(),
        );

        let mut current = WidgetRects::default();
        current.insert(
            layer_id,
            widget(moved_id, vacated_rect),
            InteractOptions::default(),
        );

        let mut shapes = Vec::new();
        super::warn_if_rect_changes_id(&mut shapes, &previous, &current, &[]);

        assert!(shapes.is_empty());
    }

    #[cfg(debug_assertions)]
    #[test]
    fn rect_id_change_warns_for_auto_id_shift() {
        use crate::{Id, InteractOptions, LayerId, Rect, Sense, WidgetRect, WidgetRects, pos2};

        let layer_id = LayerId::background();
        let parent_id = Id::unique("parent");
        let auto_id = |i: usize| parent_id.with(i);
        let rect =
            |i: usize| Rect::from_min_size(pos2(0.0, 10.0 * i as f32), crate::vec2(100.0, 10.0));

        let widget = |id, rect| WidgetRect {
            id,
            parent_id,
            layer_id,
            rect,
            interact_rect: rect,
            sense: Sense::click(),
            enabled: true,
            visible: true,
        };

        let mut previous = WidgetRects::default();
        let mut current = WidgetRects::default();
        for i in 0..5 {
            previous.insert(
                layer_id,
                widget(auto_id(i), rect(i)),
                InteractOptions::default(),
            );
            // One hidden auto id was consumed before these widgets this pass:
            current.insert(
                layer_id,
                widget(auto_id(i + 1), rect(i)),
                InteractOptions::default(),
            );
        }

        let mut shapes = Vec::new();
        super::warn_if_rect_changes_id(&mut shapes, &previous, &current, &[]);

        assert!(!shapes.is_empty(), "An automatic id shift should warn");
    }

    #[cfg(debug_assertions)]
    #[test]
    fn rect_id_change_warns_for_new_widget_replacing_existing_widget() {
        use crate::{Id, InteractOptions, LayerId, Rect, Sense, WidgetRect, WidgetRects, pos2};

        let layer_id = LayerId::background();
        let parent_id = Id::unique("parent");
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 10.0));
        let widget = |id| WidgetRect {
            id,
            parent_id,
            layer_id,
            rect,
            interact_rect: rect,
            sense: Sense::hover(),
            enabled: true,
            visible: true,
        };

        let mut previous = WidgetRects::default();
        previous.insert(
            layer_id,
            widget(Id::unique("old")),
            InteractOptions::default(),
        );

        let mut current = WidgetRects::default();
        current.insert(
            layer_id,
            widget(Id::unique("new")),
            InteractOptions::default(),
        );

        let mut shapes = Vec::new();
        super::warn_if_rect_changes_id(&mut shapes, &previous, &current, &[]);

        assert_eq!(shapes.len(), 1);

        shapes.clear();
        super::warn_if_rect_changes_id(&mut shapes, &previous, &current, &[rect]);

        assert!(shapes.is_empty());
    }

    #[test]
    fn test_font_providers_changed_mid_pass() {
        let ctx = Context::default();
        ctx.set_fonts(FontDefinitions::empty());

        let output = ctx.run_ui(Default::default(), |ui| {
            ui.label("before");
            ui.ctx().set_font_providers(vec![]);
            ui.label("after");
        });
        output.drop_without_applying_deltas();
    }

    #[test]
    fn test_fonts_before_first_pass() {
        let ctx = Context::default();
        ctx.set_fonts(FontDefinitions::empty());
        ctx.fonts(|fonts| assert_eq!(fonts.definitions(), &FontDefinitions::empty()));

        // The fonts exist now, but nothing is laid out with them, so this applies right away.
        ctx.set_fonts(FontDefinitions::default());
        ctx.fonts(|fonts| assert_eq!(fonts.definitions(), &FontDefinitions::default()));

        let output = ctx.run_ui(Default::default(), |ui| {
            ui.label("text");
        });
        output.drop_without_applying_deltas();
    }

    #[test]
    fn test_root_ui_with_begin_and_end_pass() {
        let ctx = Context::default();
        ctx.set_fonts(FontDefinitions::empty());
        ctx.begin_pass(Default::default());

        let full_rect = ctx.root_ui(|ui| ui.available_rect_before_wrap());
        ctx.root_ui(|ui| {
            Panel::left("left").exact_size(100.0).show(ui, |_| {});
        });
        let remaining_rect = ctx.root_ui(|ui| ui.available_rect_before_wrap());
        assert!(
            full_rect.left() < remaining_rect.left(),
            "The panel should consume space in the shared root Ui"
        );
        assert_eq!(remaining_rect.right(), full_rect.right());

        let output = ctx.end_pass();
        output.drop_without_applying_deltas();

        let remembered_rect = ctx
            .pass_state(|state| state.root_ui_available_rect)
            .or_else(|| ctx.prev_pass_state(|state| state.root_ui_available_rect));
        assert_eq!(remembered_rect, Some(remaining_rect));
    }

    #[test]
    fn test_root_ui_with_run_pass() {
        let ctx = Context::default();
        ctx.set_fonts(FontDefinitions::empty());
        let mut num_calls = 0;
        let output = ctx.run_pass(Default::default(), |ctx| {
            ctx.root_ui(|ui| {
                Panel::top("top").exact_size(20.0).show(ui, |_| {});
            });
            num_calls += 1;
        });
        assert_eq!(num_calls, 1);
        output.drop_without_applying_deltas();
    }

    #[test]
    #[should_panic(expected = "already borrowed")]
    fn test_root_ui_while_borrowed_panics() {
        let ctx = Context::default();
        ctx.set_fonts(FontDefinitions::empty());
        let output = ctx.run_ui(Default::default(), |ui| {
            ui.ctx().root_ui(|_| {});
        });
        output.drop_without_applying_deltas();
    }

    #[test]
    fn test_repaint_observer_sees_every_request() {
        use alloc::sync::Arc;
        use core::time::Duration;

        use crate::mutex::Mutex;

        let ctx = Context::default();

        let callback_delays = Arc::new(Mutex::new(Vec::new()));
        let observer_delays = Arc::new(Mutex::new(Vec::new()));
        ctx.set_request_repaint_callback({
            let callback_delays = Arc::clone(&callback_delays);
            move |info| callback_delays.lock().push(info.delay)
        });
        ctx.set_repaint_observer({
            let observer_delays = Arc::clone(&observer_delays);
            move |info| observer_delays.lock().push(info.delay)
        });

        ctx.request_repaint_after(Duration::from_secs(1));
        ctx.request_repaint_after(Duration::from_secs(2));

        assert_eq!(
            *callback_delays.lock(),
            [Duration::from_secs(1)],
            "The callback is only called when the repaint comes sooner"
        );
        assert_eq!(
            *observer_delays.lock(),
            [Duration::from_secs(1), Duration::from_secs(2)],
            "The observer sees every request"
        );
    }

    #[test]
    fn pointer_motion_repaints_unless_asked_not_to() {
        use crate::{Event, PointerButton, RawInput, pos2};

        let run = |motion_repaints: bool, click: bool| {
            let ctx = Context::default();
            for _ in 0..3 {
                let out = ctx.run_ui(RawInput::default(), |_| {});
                out.drop_without_applying_deltas();
            }
            let mut input = RawInput {
                repaint_on_pointer_move: motion_repaints,
                ..Default::default()
            };
            input.events.push(Event::PointerMoved(pos2(10.0, 10.0)));
            if click {
                input.events.push(Event::PointerButton {
                    pos: pos2(10.0, 10.0),
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                });
            }
            let out = ctx.run_ui(input, |_| {});
            let requested = ctx.has_requested_repaint();
            out.drop_without_applying_deltas();
            requested
        };

        assert!(!run(false, false), "motion alone must not repaint");
        assert!(run(true, false), "motion repaints by default");
        assert!(
            run(false, true),
            "a click repaints even when motion does not"
        );
    }

    #[test]
    fn test_single_pass() {
        let ctx = Context::default();
        ctx.options_mut(|o| o.max_passes = 1.try_into().unwrap());

        // A single call, no request to discard:
        {
            let mut num_calls = 0;
            let output = ctx.run_ui(Default::default(), |ui| {
                num_calls += 1;
                assert_eq!(ui.output(|o| o.num_completed_passes), 0);
                assert!(!ui.output(|o| o.requested_discard()));
                assert!(!ui.will_discard());
            });
            assert_eq!(num_calls, 1);
            assert_eq!(output.platform_output.num_completed_passes, 1);
            assert!(!output.platform_output.requested_discard());
            output.drop_without_applying_deltas();
        }

        // A single call, with a denied request to discard:
        {
            let mut num_calls = 0;
            let output = ctx.run_ui(Default::default(), |ui| {
                num_calls += 1;
                ui.request_discard("test");
                assert!(!ui.will_discard(), "The request should have been denied");
            });
            assert_eq!(num_calls, 1);
            assert_eq!(output.platform_output.num_completed_passes, 1);
            assert!(
                output.platform_output.requested_discard(),
                "The request should be reported"
            );
            assert_eq!(
                output
                    .platform_output
                    .request_discard_reasons
                    .first()
                    .unwrap()
                    .reason,
                "test"
            );
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn test_dual_pass() {
        let ctx = Context::default();
        ctx.options_mut(|o| o.max_passes = 2.try_into().unwrap());

        // Normal single pass:
        {
            let mut num_calls = 0;
            let output = ctx.run_ui(Default::default(), |ui| {
                assert_eq!(ui.output(|o| o.num_completed_passes), 0);
                assert!(!ui.output(|o| o.requested_discard()));
                assert!(!ui.will_discard());
                num_calls += 1;
            });
            assert_eq!(num_calls, 1);
            assert_eq!(output.platform_output.num_completed_passes, 1);
            assert!(!output.platform_output.requested_discard());
            output.drop_without_applying_deltas();
        }

        // Request discard once:
        {
            let mut num_calls = 0;
            let output = ctx.run_ui(Default::default(), |ui| {
                assert_eq!(ui.output(|o| o.num_completed_passes), num_calls);

                assert!(!ui.will_discard());
                if num_calls == 0 {
                    ui.request_discard("test");
                    assert!(ui.will_discard());
                }

                num_calls += 1;
            });
            assert_eq!(num_calls, 2);
            assert_eq!(output.platform_output.num_completed_passes, 2);
            assert!(
                !output.platform_output.requested_discard(),
                "The request should have been cleared when fulfilled"
            );
            output.drop_without_applying_deltas();
        }

        // Request discard twice:
        {
            let mut num_calls = 0;
            let output = ctx.run_ui(Default::default(), |ui| {
                assert_eq!(ui.output(|o| o.num_completed_passes), num_calls);

                assert!(!ui.will_discard());
                ui.request_discard("test");
                if num_calls == 0 {
                    assert!(ui.will_discard(), "First request granted");
                } else {
                    assert!(!ui.will_discard(), "Second request should be denied");
                }

                num_calls += 1;
            });
            assert_eq!(num_calls, 2);
            assert_eq!(output.platform_output.num_completed_passes, 2);
            assert!(
                output.platform_output.requested_discard(),
                "The unfulfilled request should be reported"
            );
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn test_multi_pass() {
        let ctx = Context::default();
        ctx.options_mut(|o| o.max_passes = 10.try_into().unwrap());

        // Request discard three times:
        {
            let mut num_calls = 0;
            let output = ctx.run_ui(Default::default(), |ui| {
                assert_eq!(ui.output(|o| o.num_completed_passes), num_calls);

                assert!(!ui.will_discard());
                if num_calls <= 2 {
                    ui.request_discard("test");
                    assert!(ui.will_discard());
                }

                num_calls += 1;
            });
            assert_eq!(num_calls, 4);
            assert_eq!(output.platform_output.num_completed_passes, 4);
            assert!(
                !output.platform_output.requested_discard(),
                "The request should have been cleared when fulfilled"
            );
            output.drop_without_applying_deltas();
        }
    }

    fn content_rect_after_pass(ctx: &Context, screen_size: crate::Vec2) -> crate::Rect {
        let input = crate::RawInput {
            screen_rect: Some(crate::Rect::from_min_size(crate::Pos2::ZERO, screen_size)),
            ..Default::default()
        };
        let mut content_rect = None;
        let output = ctx.run_ui(input, |ui| content_rect = Some(ui.ctx().content_rect()));
        output.drop_without_applying_deltas();
        content_rect.expect("the ui closure runs")
    }

    #[test]
    fn test_zoom_factor_set_before_the_first_pass() {
        let ctx = Context::default();
        ctx.set_fonts(FontDefinitions::empty());
        ctx.set_zoom_factor(0.5);

        // The backend measured the window at the old zoom factor of 1.
        let content_rect = content_rect_after_pass(&ctx, crate::vec2(400.0, 300.0));

        assert_eq!(content_rect.size(), crate::vec2(800.0, 600.0));
    }

    #[test]
    fn test_zoom_factor_changed_after_the_first_pass() {
        let ctx = Context::default();
        ctx.set_fonts(FontDefinitions::empty());
        content_rect_after_pass(&ctx, crate::vec2(400.0, 300.0));
        ctx.set_zoom_factor(0.5);

        // A later zoom change scales the previous pass's rect, whatever size the
        // backend sends with it.
        let content_rect = content_rect_after_pass(&ctx, crate::vec2(123.0, 45.0));

        assert_eq!(content_rect.size(), crate::vec2(800.0, 600.0));
    }
}
