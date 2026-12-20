//! Audio controls shared by the details panel, the status bar and Settings.

use std::rc::Rc;

use gpui::{ClickEvent, Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    ui::{row, slider, switch},
};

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
                    this.commit_audio();
                    cx.notify();
                });
            },
        )
    }

    /// The "Audio" block of the details panel: this wallpaper's overrides of the global settings.
    pub(crate) fn audio_section(&self, index: usize, cx: &mut Context<Self>) -> Div {
        let key = self.library[index].key();
        let current = self.overrides.get(&key).cloned().unwrap_or_default();
        let volume = current.volume.unwrap_or(self.settings.volume);
        let muted = current.muted.unwrap_or(self.settings.mute_audio);
        let reactive = current.reactive.unwrap_or(self.settings.audio_reactive);
        let dim = |overridden: bool| rgb(if overridden { theme::FG } else { theme::MUTED });

        let reset = (!current.is_empty()).then(|| {
            let key = key.clone();
            div()
                .id("reset-audio")
                .text_xs()
                .text_color(rgb(theme::ACCENT))
                .cursor_pointer()
                .child("Reset to global")
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.overrides.remove(&key);
                    this.commit_audio();
                    cx.notify();
                }))
        });

        let volume_key = key.clone();
        let volume_row = row(
            "Volume",
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(self.volume_slider(
                    "wallpaper-volume",
                    volume,
                    104.,
                    move |this, value| this.set_override(&volume_key, |o| o.volume = Some(value)),
                    cx,
                ))
                .child(
                    div()
                        .w(px(48.))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .text_color(dim(current.volume.is_some()))
                        .child(format!("{volume}%")),
                ),
        );

        let mute_key = key.clone();
        let mute_row = row(
            "Mute",
            switch("wallpaper-mute", muted).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.set_override(&mute_key, |o| o.muted = Some(!muted));
                this.commit_audio();
                cx.notify();
            })),
        );

        let reactive_key = key;
        let reactive_row = row(
            "Audio reactive effects",
            switch("wallpaper-reactive", reactive).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.set_override(&reactive_key, |o| o.reactive = Some(!reactive));
                this.commit_audio();
                cx.notify();
            })),
        );

        // Same wallpaper on several monitors: say which one has the sound.
        let plan = self.audio_plan();
        let showing: Vec<&(String, usize, bool)> = plan.iter().filter(|(_, wallpaper, _)| *wallpaper == index).collect();
        let shared = (showing.len() > 1).then(|| {
            let owner = showing.iter().find(|(_, _, silent)| !silent).map(|(name, _, _)| name.clone()).unwrap_or_default();
            div()
                .text_xs()
                .text_color(rgb(theme::MUTED))
                .child(format!("Playing on {} monitors. Only {owner} has sound, so it is not doubled.", showing.len()))
        });

        div()
            .flex()
            .flex_col()
            .gap_3()
            .pt_4()
            .border_t_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(div().font_weight(FontWeight::BOLD).child("Audio"))
                    .children(reset),
            )
            .child(volume_row)
            .child(mute_row)
            .child(reactive_row)
            .children(shared)
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::MUTED))
                    .child("Overrides the global audio settings for this wallpaper. Unset values use the global ones."),
            )
    }
}
