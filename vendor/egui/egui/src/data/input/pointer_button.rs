#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum PointerButton {
    Primary = 0,

    Secondary = 1,

    Middle = 2,

    Extra1 = 3,

    Extra2 = 4,
}

pub const NUM_POINTER_BUTTONS: usize = 5;
