use crate::SizedAtomKind;
use emath::Vec2;

#[derive(Clone, Debug)]
pub struct SizedAtom<'a> {
    pub id: Option<crate::IdSalt>,

    pub(crate) grow: bool,

    pub size: Vec2,

    pub intrinsic_size: Vec2,

    pub align: emath::Align2,

    pub kind: SizedAtomKind<'a>,
}

impl SizedAtom<'_> {
    pub fn is_grow(&self) -> bool {
        self.grow
    }
}
