//! Keyboard support: what can be reached with Tab, and how the focus is shown.
//! gpui already presses a focused clickable element on Enter or Space.

use gpui::{InteractiveElement, Styled as _, rgb};

use crate::theme;

pub trait Keyboard: InteractiveElement + Sized {
    /// Makes the element a Tab stop, marked while the keyboard is on it.
    fn keyboard(self) -> Self {
        self.tab_index(0).focus_visible(|style| style.border_color(rgb(theme::accent())).bg(rgb(theme::accent_soft())))
    }

    /// For elements whose background means something (switches, colour swatches): only the
    /// border changes, so the element needs one.
    fn keyboard_outline(self) -> Self {
        self.tab_index(0).focus_visible(|style| style.border_color(rgb(theme::fg())))
    }
}

impl<E: InteractiveElement> Keyboard for E {}

/// Where the arrow keys take the cursor of a grid of `count` tiles. `None` for other keys.
pub fn grid_move(key: &str, at: usize, columns: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let at = at.min(last);
    Some(match key {
        "left" => at.saturating_sub(1),
        "right" => (at + 1).min(last),
        "up" => at.checked_sub(columns).unwrap_or(at),
        // From the row above a shorter last row, go to the last tile.
        "down" if at / columns.max(1) < last / columns.max(1) => (at + columns).min(last),
        "down" => at,
        "home" => 0,
        "end" => last,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_stay_inside_the_grid() {
        let go = |key, at| grid_move(key, at, 3, 8);
        assert_eq!(go("left", 0), Some(0));
        assert_eq!(go("right", 7), Some(7));
        assert_eq!(go("up", 1), Some(1));
        assert_eq!(go("down", 1), Some(4));
        assert_eq!(go("down", 5), Some(7));
        assert_eq!(go("down", 6), Some(6));
        assert_eq!(go("end", 0), Some(7));
        assert_eq!(go("a", 0), None);
        assert_eq!(grid_move("down", 0, 3, 0), None);
    }
}
