//! Playlist transitions.
//!
//! The renderer is an external program and cannot blend two wallpapers, so a transition is
//! drawn by the app: an overlay shows a still of the old wallpaper above the renderer, the new
//! renderer starts underneath, and the still is then animated away.
//!
//! - this file   the `Transition` choice and the geometry of one animation frame
//! - `fade`      Fade, Fade to black
//! - `slide`     Horizontal slide, Vertical slide
//! - `wipe`      Horizontal fade, Vertical fade (a soft edge crossing the screen)
//! - `capture`   the still of the old wallpaper
//! - `overlay`   the layer-shell window that draws the frames
//! - `engine`    runs a transition around a wallpaper change
//!
//! Only effects whose look follows from their name are here. To add one, add the variant and
//! make `Transition::frame` describe it.

mod capture;
mod engine;
mod fade;
mod overlay;
mod slide;
mod wipe;

use serde::{Deserialize, Serialize};

pub(crate) use capture::frame_path;
pub(crate) use engine::{PlaylistLayer, TransitionState, unavailable};

pub const MIN_MS: u32 = 200;
pub const MAX_MS: u32 = 3000;
pub const DEFAULT_MS: u32 = 1000;

/// The transition between two wallpapers of a playlist.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    /// The renderer is simply restarted.
    #[default]
    None,
    /// The old wallpaper stays up until the new one has drawn, then cuts to it.
    NoneNoFlicker,
    /// One of `ANIMATED`, picked at every change.
    Random,
    Fade,
    FadeBlack,
    SlideHorizontal,
    SlideVertical,
    FadeHorizontal,
    FadeVertical,
    /// A name written by another version: no transition rather than losing the playlists.
    #[serde(other)]
    Unknown,
}

/// A rectangle in fractions of the screen (0 to 1).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const SCREEN: Rect = Rect { x: 0., y: 0., w: 1., h: 1. };
}

/// A part of the old still that is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Piece {
    /// Where on screen it shows.
    pub clip: Rect,
    /// How far the still has moved, in screens.
    pub shift: (f32, f32),
    pub opacity: f32,
}

/// Everything the overlay draws at one moment. What it leaves empty shows the new wallpaper.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Frame {
    pub pieces: Vec<Piece>,
    /// Opacity of a black layer over the whole screen.
    pub black: f32,
}

/// The whole still, unmoved.
fn still(opacity: f32) -> Frame {
    Frame { pieces: vec![Piece { clip: Rect::SCREEN, shift: (0., 0.), opacity }], black: 0. }
}

impl Transition {
    /// The order of the drop-down.
    pub const CHOICES: [Transition; 9] = [
        Transition::NoneNoFlicker,
        Transition::None,
        Transition::Random,
        Transition::Fade,
        Transition::FadeBlack,
        Transition::SlideHorizontal,
        Transition::SlideVertical,
        Transition::FadeHorizontal,
        Transition::FadeVertical,
    ];

    pub const ANIMATED: [Transition; 6] = [
        Transition::Fade,
        Transition::FadeBlack,
        Transition::SlideHorizontal,
        Transition::SlideVertical,
        Transition::FadeHorizontal,
        Transition::FadeVertical,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Transition::None | Transition::Unknown => "None",
            Transition::NoneNoFlicker => "None (less flicker)",
            Transition::Random => "Random",
            Transition::Fade => "Fade",
            Transition::FadeBlack => "Fade to black",
            Transition::SlideHorizontal => "Horizontal slide",
            Transition::SlideVertical => "Vertical slide",
            Transition::FadeHorizontal => "Horizontal fade",
            Transition::FadeVertical => "Vertical fade",
        }
    }

    /// Whether the old still has to be on screen during the change.
    pub fn uses_overlay(self) -> bool {
        !matches!(self, Transition::None | Transition::Unknown)
    }

    /// Whether the duration setting matters.
    pub fn is_timed(self) -> bool {
        self == Transition::Random || Self::ANIMATED.contains(&self)
    }

    /// Turns Random into one effect; `roll` is any number.
    pub fn resolve(self, roll: usize) -> Transition {
        match self {
            Transition::Random => Self::ANIMATED[roll % Self::ANIMATED.len()],
            other => other,
        }
    }

    /// What to draw at `progress` (0: only the old wallpaper, 1: only the new one).
    pub fn frame(self, progress: f32) -> Frame {
        let p = progress.clamp(0., 1.);
        if p >= 1. {
            return Frame::default();
        }
        match self {
            Transition::Fade => fade::fade(p),
            Transition::FadeBlack => fade::through_black(p),
            Transition::SlideHorizontal => slide::horizontal(p),
            Transition::SlideVertical => slide::vertical(p),
            Transition::FadeHorizontal => wipe::horizontal(p),
            Transition::FadeVertical => wipe::vertical(p),
            // No animation: the still until the end. `Random` is resolved before this.
            Transition::None | Transition::NoneNoFlicker | Transition::Random | Transition::Unknown => still(1.),
        }
    }
}

/// Slow start and end.
pub(crate) fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_starts_on_the_old_wallpaper_and_ends_on_the_new_one() {
        for transition in Transition::ANIMATED {
            let start = transition.frame(0.);
            assert_eq!(start.black, 0., "{transition:?}");
            let covered: f32 = start.pieces.iter().map(|piece| piece.clip.w * piece.clip.h * piece.opacity).sum();
            assert!((covered - 1.).abs() < 0.001, "{transition:?} covers {covered} at the start");
            assert_eq!(transition.frame(1.), Frame::default(), "{transition:?}");
            for step in 0..=20 {
                for piece in transition.frame(step as f32 / 20.).pieces {
                    let c = piece.clip;
                    assert!(c.x >= 0. && c.y >= 0. && c.x + c.w <= 1.001 && c.y + c.h <= 1.001, "{transition:?} {c:?}");
                    assert!((0. ..=1.).contains(&piece.opacity));
                }
            }
        }
    }

    #[test]
    fn random_picks_an_animated_effect() {
        for roll in 0..20 {
            assert!(Transition::ANIMATED.contains(&Transition::Random.resolve(roll)));
        }
        assert_eq!(Transition::Fade.resolve(7), Transition::Fade);
    }

    #[test]
    fn names_from_elsewhere_do_not_break_loading() {
        let read: Transition = serde_json::from_str("\"tornado\"").unwrap();
        assert_eq!(read, Transition::Unknown);
        assert!(!read.uses_overlay());
    }
}
