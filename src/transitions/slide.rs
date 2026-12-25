//! Horizontal and vertical slide: the old wallpaper moves off the screen (to the left, or up)
//! and uncovers the new one. The new one does not move, because it is the live renderer.

use super::{Frame, Piece, Rect};

fn slid(clip: Rect, shift: (f32, f32)) -> Frame {
    Frame { pieces: vec![Piece { clip, shift, opacity: 1. }], black: 0. }
}

pub fn horizontal(p: f32) -> Frame {
    slid(Rect { w: 1. - p, ..Rect::SCREEN }, (-p, 0.))
}

pub fn vertical(p: f32) -> Frame {
    slid(Rect { h: 1. - p, ..Rect::SCREEN }, (0., -p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halfway_the_old_wallpaper_is_half_off_screen() {
        let piece = horizontal(0.5).pieces[0];
        assert_eq!(piece.clip.w, 0.5);
        assert_eq!(piece.shift, (-0.5, 0.));
    }
}
