use crate::Response;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HighlightState {
    #[default]
    Idle,

    Hovered,

    Active,
}

impl HighlightState {
    pub fn new(hovered: bool, active: bool) -> Self {
        if active {
            Self::Active
        } else if hovered {
            Self::Hovered
        } else {
            Self::Idle
        }
    }
}

impl From<&Response> for HighlightState {
    fn from(response: &Response) -> Self {
        Self::new(response.hovered(), response.is_pointer_button_down_on())
    }
}
