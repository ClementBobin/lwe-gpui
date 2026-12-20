//! The volume slider shared by the details panel, the status bar and Settings.

use std::rc::Rc;

use gpui::{Context, Div, Stateful};

use crate::{app::Shell, ui::slider};

impl Shell {
    /// A volume slider. `set` stores the value while dragging; releasing the mouse applies it.
    pub(crate) fn volume_slider(
        &self,
        id: &'static str,
        value: u8,
        width: f32,
        set: impl Fn(&mut Shell, u8) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let set = Rc::new(set);
        let on_set = cx.entity();
        let on_commit = cx.entity();
        slider(
            id,
            value,
            width,
            move |value, _, app| {
                let set = set.clone();
                on_set.update(app, |this, cx| {
                    set(this, value);
                    cx.notify();
                });
            },
            move |_, app| {
                on_commit.update(app, |this, cx| {
                    this.commit_playback();
                    cx.notify();
                });
            },
        )
    }
}
