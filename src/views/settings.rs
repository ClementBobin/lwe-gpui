use gpui::{ClickEvent, Context, Div, Stateful, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    types::{Scaling, Settings},
    ui::{button, heading, row, section, switch},
};

impl Shell {
    fn toggle(
        &self,
        label: &'static str,
        on: bool,
        field: fn(&mut Settings) -> &mut bool,
        cx: &mut Context<Self>,
    ) -> Div {
        self.toggle_with(label, on, field, false, cx)
    }

    /// A toggle that restarts the running renderers right away (audio settings).
    fn live_toggle(
        &self,
        label: &'static str,
        on: bool,
        field: fn(&mut Settings) -> &mut bool,
        cx: &mut Context<Self>,
    ) -> Div {
        self.toggle_with(label, on, field, true, cx)
    }

    fn toggle_with(
        &self,
        label: &'static str,
        on: bool,
        field: fn(&mut Settings) -> &mut bool,
        live: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        row(
            label,
            switch(label, on).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let value = field(&mut this.settings);
                *value = !*value;
                if live {
                    this.commit_audio();
                } else {
                    this.save_settings();
                }
                cx.notify();
            })),
        )
    }

    /// Buttons side by side; the one equal to `current` is highlighted.
    fn choice<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        options: &[(&'static str, T)],
        current: T,
        set: fn(&mut Settings, T),
        cx: &mut Context<Self>,
    ) -> Div {
        div().flex().gap_1().children(options.iter().enumerate().map(|(i, &(label, value))| {
            button((id, i), label, current == value).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    set(&mut this.settings, value);
                    this.save_settings();
                    cx.notify();
                },
            ))
        }))
    }

    fn volume_control(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(self.volume_slider("settings-volume", self.settings.volume, 200., |this, value| this.settings.volume = value, cx))
            .child(div().w(px(44.)).text_right().child(format!("{}%", self.settings.volume)))
    }

    pub(crate) fn settings_page(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let s = self.settings.clone();
        let scalings: Vec<_> = Scaling::ALL.iter().map(|&m| (m.label(), m)).collect();

        let mut general_rows = vec![
            self.toggle("Pause on fullscreen apps", s.pause_on_fullscreen, |s| &mut s.pause_on_fullscreen, cx),
            self.toggle("Show status bar", s.show_status_bar, |s| &mut s.show_status_bar, cx),
            self.toggle(
                "Keep running in the tray when the window closes",
                s.run_in_background,
                |s| &mut s.run_in_background,
                cx,
            ),
        ];
        if self.tray.is_none() {
            general_rows.push(div().text_color(rgb(theme::MUTED)).child(
                "No system tray found (it needs a StatusNotifier host), so closing the window quits the app.",
            ));
        }
        let general = section("General", general_rows);
        let audio = section(
            "Audio",
            vec![
                row("Volume", self.volume_control(cx)),
                self.live_toggle("Mute audio", s.mute_audio, |s| &mut s.mute_audio, cx),
                self.live_toggle(
                    "Keep playing when other apps play audio",
                    s.keep_playing_with_other_audio,
                    |s| &mut s.keep_playing_with_other_audio,
                    cx,
                ),
                self.live_toggle("Audio reactive effects", s.audio_reactive, |s| &mut s.audio_reactive, cx),
            ],
        );
        let display = section(
            "Display",
            vec![
                row(
                    "Maximum FPS",
                    self.choice("fps", &[("30", 30), ("60", 60), ("90", 90), ("144", 144)], s.fps, |s, v| s.fps = v, cx),
                ),
                row("Default scaling", self.choice("scaling", &scalings, s.scaling, |s, v| s.scaling = v, cx)),
                self.toggle("Disable mouse interaction", s.disable_mouse, |s| &mut s.disable_mouse, cx),
                self.toggle("Disable parallax effect", s.disable_parallax, |s| &mut s.disable_parallax, cx),
                self.toggle("Disable particle effects", s.disable_particles, |s| &mut s.disable_particles, cx),
            ],
        );

        div()
            .id("settings")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .p(px(theme::PAGE_PAD))
            .child(heading("Settings", "Saved automatically. Audio changes apply right away; other renderer options apply the next time you press Apply."))
            .child(general)
            .child(audio)
            .child(display)
            .child(div().text_color(rgb(theme::MUTED)).child(
                "Saved in ~/.config/lwe-gpui/settings.json. Workshop options are edited there: \
                 steam_api_key (to browse) and steam_user (for steamcmd downloads).",
            ))
    }
}
