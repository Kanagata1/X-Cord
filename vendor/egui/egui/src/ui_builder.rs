use alloc::sync::Arc;

#[expect(unused_imports)] // Used for doclinks
use crate::Ui;
use crate::{
    AsIdSalt, ClosableTag, Id, IdSalt, LayerId, Layout, Rect, Sense, Style, UiStackInfo,
    class::{Classes, HasClasses},
};

#[must_use]
#[derive(Clone, Default)]
pub struct UiBuilder {
    pub id_source: Option<IdSource>,
    pub ui_stack_info: UiStackInfo,
    pub layer_id: Option<LayerId>,
    pub max_rect: Option<Rect>,
    pub layout: Option<Layout>,
    pub disabled: bool,
    pub invisible: bool,

    pub sizing_pass: Option<bool>,
    pub style: Option<Arc<Style>>,
    pub sense: Option<Sense>,
    pub accessibility_parent: Option<Id>,
    pub accessibility_label: Option<String>,
    pub accessibility_role: Option<crate::accesskit::Role>,
    pub classes: Classes,
}

#[derive(Clone, Copy)]
pub enum IdSource {
    Explicit(Id),

    Child(IdSalt),
}

impl UiBuilder {
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn id_salt(mut self, id_salt: impl AsIdSalt) -> Self {
        self.id_source = Some(IdSource::Child(IdSalt::new(id_salt)));
        self
    }

    #[inline]
    pub fn scope_id(mut self, scope_id: Id) -> Self {
        self.id_source = Some(IdSource::Explicit(scope_id));
        self
    }

    #[deprecated = "Renamed to `UiBuilder::scope_id`"]
    #[inline]
    pub fn id(self, id: Id) -> Self {
        self.scope_id(id)
    }

    #[inline]
    pub fn ui_stack_info(mut self, ui_stack_info: UiStackInfo) -> Self {
        self.ui_stack_info = ui_stack_info;
        self
    }

    #[inline]
    pub fn layer_id(mut self, layer_id: LayerId) -> Self {
        self.layer_id = Some(layer_id);
        self
    }

    #[inline]
    pub fn max_rect(mut self, max_rect: Rect) -> Self {
        self.max_rect = Some(max_rect);
        self
    }

    #[inline]
    pub fn layout(mut self, layout: Layout) -> Self {
        self.layout = Some(layout);
        self
    }

    #[inline]
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    #[inline]
    pub fn invisible(mut self) -> Self {
        self.invisible = true;
        self.disabled = true;
        self
    }

    #[inline]
    pub fn sizing_pass(mut self) -> Self {
        self.sizing_pass = Some(true);
        self
    }

    #[inline]
    pub fn no_sizing_pass(mut self) -> Self {
        self.sizing_pass = Some(false);
        self
    }

    #[inline]
    pub fn style(mut self, style: impl Into<Arc<Style>>) -> Self {
        self.style = Some(style.into());
        self
    }

    #[inline]
    pub fn sense(mut self, sense: Sense) -> Self {
        self.sense = Some(sense);
        self
    }

    #[inline]
    pub fn closable(mut self) -> Self {
        self.ui_stack_info
            .tags
            .insert(ClosableTag::NAME, Some(Arc::new(ClosableTag::default())));
        self
    }

    #[inline]
    pub fn accessibility_parent(mut self, parent_id: Id) -> Self {
        self.accessibility_parent = Some(parent_id);
        self
    }

    #[inline]
    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    #[inline]
    pub fn accessibility_role(mut self, role: crate::accesskit::Role) -> Self {
        self.accessibility_role = Some(role);
        self
    }
}

impl HasClasses for UiBuilder {
    fn classes(&self) -> &Classes {
        &self.classes
    }

    fn classes_mut(&mut self) -> &mut Classes {
        &mut self.classes
    }
}
