use crate::{Atom, FontSelection, IdSalt, Ui};
use emath::Vec2;

pub trait AtomExt<'a> {
    fn atom_id(self, id: IdSalt) -> Atom<'a>;

    fn atom_size(self, size: Vec2) -> Atom<'a>;

    fn atom_grow(self, grow: bool) -> Atom<'a>;

    fn atom_shrink(self, shrink: bool) -> Atom<'a>;

    fn atom_max_size(self, max_size: Vec2) -> Atom<'a>;

    fn atom_max_width(self, max_width: f32) -> Atom<'a>;

    fn atom_max_height(self, max_height: f32) -> Atom<'a>;

    fn atom_max_height_font_size(self, ui: &Ui) -> Atom<'a>
    where
        Self: Sized,
    {
        let font_selection = FontSelection::default();
        let font_id = font_selection.resolve(ui.style());
        let height = ui.fonts_mut(|f| f.row_height(&font_id));
        self.atom_max_height(height)
    }

    fn atom_align(self, align: emath::Align2) -> Atom<'a>;
}

impl<'a, T> AtomExt<'a> for T
where
    T: Into<Atom<'a>> + Sized,
{
    fn atom_id(self, id: IdSalt) -> Atom<'a> {
        let mut atom = self.into();
        atom.id = Some(id);
        atom
    }

    fn atom_size(self, size: Vec2) -> Atom<'a> {
        let mut atom = self.into();
        atom.size = Some(size);
        atom
    }

    fn atom_grow(self, grow: bool) -> Atom<'a> {
        let mut atom = self.into();
        atom.grow = grow;
        atom
    }

    fn atom_shrink(self, shrink: bool) -> Atom<'a> {
        let mut atom = self.into();
        atom.shrink = shrink;
        atom
    }

    fn atom_max_size(self, max_size: Vec2) -> Atom<'a> {
        let mut atom = self.into();
        atom.max_size = max_size;
        atom
    }

    fn atom_max_width(self, max_width: f32) -> Atom<'a> {
        let mut atom = self.into();
        atom.max_size.x = max_width;
        atom
    }

    fn atom_max_height(self, max_height: f32) -> Atom<'a> {
        let mut atom = self.into();
        atom.max_size.y = max_height;
        atom
    }

    fn atom_align(self, align: emath::Align2) -> Atom<'a> {
        let mut atom = self.into();
        atom.align = align;
        atom
    }
}
