//! Horizontal and vertical fade: the old wallpaper fades out behind a soft edge that crosses
//! the screen (left to right, or top to bottom).

use super::{Frame, Piece, Rect};

/// Width of the soft edge, as a part of the screen.
const EDGE: f32 = 0.25;
/// Strips that make up the soft edge.
const STRIPS: usize = 32;

/// The visible strips along one axis as `(start, length, opacity)`.
fn strips(p: f32) -> Vec<(f32, f32, f32)> {
    // The soft edge starts fully before the screen and ends fully after it.
    let from = p * (1. + EDGE) - EDGE;
    let mut found = Vec::new();
    for i in 0..STRIPS {
        let a = (from + EDGE * i as f32 / STRIPS as f32).clamp(0., 1.);
        let b = (from + EDGE * (i + 1) as f32 / STRIPS as f32).clamp(0., 1.);
        if b > a {
            let opacity = (((a + b) / 2. - from) / EDGE).clamp(0., 1.);
            found.push((a, b - a, opacity));
        }
    }
    let solid = (from + EDGE).clamp(0., 1.);
    if solid < 1. {
        found.push((solid, 1. - solid, 1.));
    }
    found
}

fn frame(p: f32, clip: fn(f32, f32) -> Rect) -> Frame {
    // At the very start the edge is still outside, so the still is drawn whole.
    if p <= 0. {
        return super::still(1.);
    }
    let pieces = strips(p).into_iter().map(|(at, length, opacity)| Piece { clip: clip(at, length), shift: (0., 0.), opacity });
    Frame { pieces: pieces.collect(), black: 0. }
}

pub fn horizontal(p: f32) -> Frame {
    frame(p, |x, w| Rect { x, w, ..Rect::SCREEN })
}

pub fn vertical(p: f32) -> Frame {
    frame(p, |y, h| Rect { y, h, ..Rect::SCREEN })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_goes_from_clear_to_solid() {
        let pieces = horizontal(0.5).pieces;
        assert!(pieces.windows(2).all(|pair| pair[0].opacity <= pair[1].opacity));
        assert!(pieces[0].opacity < 0.1);
        assert_eq!(pieces.last().unwrap().opacity, 1.);
        assert!(pieces[0].clip.x > 0.3, "the left part already shows the new wallpaper");
    }
}
