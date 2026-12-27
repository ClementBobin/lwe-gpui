//! Fade and Fade to black.

use super::{Frame, still};

/// The old wallpaper dissolves into the new one.
pub fn fade(p: f32) -> Frame {
    still(1. - p)
}

/// First half: the old wallpaper darkens to black. Second half: the new one comes out of it.
pub fn through_black(p: f32) -> Frame {
    if p < 0.5 {
        Frame { black: p * 2., ..still(1.) }
    } else {
        Frame { pieces: Vec::new(), black: (1. - p) * 2. }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_of_a_fade_to_black_is_black() {
        let middle = through_black(0.5);
        assert!(middle.pieces.is_empty());
        assert_eq!(middle.black, 1.);
    }
}
