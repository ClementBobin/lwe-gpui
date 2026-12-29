//! The options panel of the playlist editor and its drop-downs.

use crate::ui::keyboard::Keyboard as _;
use gpui::{
    ClickEvent, Context, Div, ElementId, KeyDownEvent, Stateful, Window, deferred, div, prelude::*, px, rgb,
};

use crate::{
    app::{EditorMenu, Popup, Shell},
    theme,
    transitions::{MAX_MS, MIN_MS, Transition},
    types::{IntervalUnit, Playlist, PlaylistDraft, PlaylistOverrides, Scaling, parse_interval},
    ui::{button, edit_text, icon, popup_item, slider, stepper, switch, text_field, tinted_button},
};

/// Width of the editor's options panel, and of the controls in it.
pub(crate) const PANEL_W: f32 = 320.;
const CONTROL_W: f32 = PANEL_W - 34.;
/// Step of the transition time slider.
const MS_STEP: u32 = 100;

/// A captioned control of the card.
fn field(label: &'static str, control: impl IntoElement) -> Div {
    div().flex().flex_col().gap_1().child(div().text_color(rgb(theme::muted())).child(label)).child(control)
}

/// The box that opens a drop-down.
pub(crate) fn select_box(id: impl Into<ElementId>, label: String, width: f32) -> Stateful<Div> {
    div()
        .id(id)
        .keyboard()
        .w(px(width))
        .h(px(32.))
        .px_3()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_color(rgb(theme::line()))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::raised())))
        .child(div().truncate().child(label))
        .child(icon("chevron-down", 13., theme::muted()))
}

impl Shell {
    /// Changes the playlist being edited.
    pub(crate) fn edit_draft(&mut self, change: impl FnOnce(&mut PlaylistDraft), cx: &mut Context<Self>) {
        if let Some(draft) = self.draft.as_mut() {
            change(draft);
            draft.error = None;
            cx.notify();
        }
    }

    /// A drop-down of the editor: `button` opens it, `panel` is what it holds.
    fn editor_menu(
        &self,
        menu: EditorMenu,
        button: Stateful<Div>,
        width: f32,
        panel: impl FnOnce(&mut Context<Self>) -> Vec<gpui::AnyElement>,
        cx: &mut Context<Self>,
    ) -> Div {
        let open = self.popup == Some(Popup::Editor(menu));
        let button = button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.popup = if open { None } else { Some(Popup::Editor(menu)) };
            cx.notify();
        }));
        let panel = open.then(|| {
            deferred(
                div()
                    .id("editor-menu")
                    .track_focus(&self.popup_focus)
                    .tab_group()
                    .absolute()
                    .top_10()
                    .right_0()
                    .w(px(width))
                    .max_h(px(440.))
                    .overflow_y_scroll()
                    .occlude()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_1()
                    .rounded_xl()
                    .bg(rgb(theme::card()))
                    .border_1()
                    .border_color(rgb(theme::line()))
                    .children(panel(cx)),
            )
            .with_priority(2)
        });
        div().relative().child(button).children(panel)
    }

    /// A drop-down with one line per choice.
    fn choice_menu<T: Copy + PartialEq + 'static>(
        &self,
        menu: EditorMenu,
        current: T,
        choices: Vec<(T, &'static str)>,
        width: f32,
        pick: fn(&mut PlaylistDraft, T),
        cx: &mut Context<Self>,
    ) -> Div {
        let label = choices.iter().find(|(value, _)| *value == current).map_or("None", |(_, label)| label);
        let button = select_box(("editor-select", menu as usize), label.to_string(), width);
        self.editor_menu(menu, button, width.max(120.), move |cx| {
            choices
                .into_iter()
                .enumerate()
                .map(|(i, (value, label))| {
                    popup_item(("editor-choice", i), value == current, div().child(label))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.popup = None;
                            this.edit_draft(|draft| pick(draft, value), cx);
                        }))
                        .into_any_element()
                })
                .collect()
        }, cx)
    }

    fn interval_control(&self, draft: &PlaylistDraft, window: &Window, cx: &mut Context<Self>) -> Div {
        let number = text_field("playlist-interval", &self.interval_focus, &draft.interval_text, "5", CONTROL_W - 98., window)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                let digit = event.keystroke.key_char.as_deref().is_some_and(|c| c.chars().all(|c| c.is_ascii_digit()));
                if !(digit || event.keystroke.key == "backspace") {
                    return;
                }
                this.edit_draft(
                    |draft| {
                        if edit_text(&mut draft.interval_text, event, 5)
                            && let Some(secs) = parse_interval(&draft.interval_text, draft.unit)
                        {
                            draft.playlist.interval_secs = secs;
                        }
                    },
                    cx,
                );
            }));
        let unit = self.choice_menu(
            EditorMenu::Unit,
            draft.unit,
            IntervalUnit::ALL.map(|unit| (unit, unit.label())).to_vec(),
            90.,
            |draft, unit| {
                draft.unit = unit;
                if let Some(secs) = parse_interval(&draft.interval_text, unit) {
                    draft.playlist.interval_secs = secs;
                }
            },
            cx,
        );
        div().flex().gap_2().child(number).child(unit)
    }

    /// One "Default / On / Off" line under "Overrides". "Default" leaves the global setting.
    fn override_choice(
        &self,
        menu: EditorMenu,
        label: &'static str,
        value: Option<bool>,
        pick: fn(&mut PlaylistDraft, Option<bool>),
        cx: &mut Context<Self>,
    ) -> Div {
        let choices = vec![(None, "Default"), (Some(true), "On"), (Some(false), "Off")];
        let select = self.choice_menu(menu, value, choices, 110., pick, cx);
        div().flex().justify_between().items_center().gap_2().child(div().min_w_0().child(label)).child(select)
    }

    fn overrides_section(&self, draft: &PlaylistDraft, cx: &mut Context<Self>) -> Div {
        let overrides = draft.playlist.overrides.clone();
        let count = overrides.count();
        let open = draft.overrides_open;
        let label = if count == 0 { "Overrides".to_string() } else { format!("Overrides ({count} changed)") };
        let color = if open { theme::accent() } else { theme::fg() };
        let header = tinted_button("overrides-toggle", "sliders", label, color)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.popup = None;
                this.edit_draft(|draft| draft.overrides_open = !draft.overrides_open, cx);
            }));
        let section = div().flex().flex_col().gap_2().child(header);
        if !open {
            return section;
        }

        let effective = overrides.apply(&self.settings);
        // "Default" leaves it unset; `Scaling::Default` (the renderer's own) is "Renderer".
        let scaling = self.choice_menu(
            EditorMenu::Scaling,
            overrides.scaling,
            vec![
                (None, "Default"),
                (Some(Scaling::Fill), "Fill"),
                (Some(Scaling::Fit), "Fit"),
                (Some(Scaling::Stretch), "Stretch"),
                (Some(Scaling::Default), "Renderer"),
            ],
            110.,
            |draft, scaling| draft.playlist.overrides.scaling = scaling,
            cx,
        );
        let shell = cx.entity();
        let volume = slider(
            "override-volume",
            effective.volume,
            140.,
            move |value, _, cx| {
                shell.update(cx, |this, cx| this.edit_draft(|draft| draft.playlist.overrides.volume = Some(value), cx));
            },
            |_, _| {},
        );
        section
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::muted()))
                    .child("For this playlist only. \"Default\" uses the global setting."),
            )
            .child(div().flex().justify_between().items_center().gap_2().child("Scaling").child(scaling))
            .child(
                div().flex().justify_between().items_center().gap_2().child("Volume").child(
                    div().flex().items_center().gap_2().child(volume).child(
                        div().w(px(36.)).text_xs().text_color(rgb(theme::muted())).child(format!("{}%", effective.volume)),
                    ),
                ),
            )
            .child(self.override_choice(EditorMenu::Reactive, "Audio reactive", overrides.reactive, |d, v| d.playlist.overrides.reactive = v, cx))
            .child(self.override_choice(EditorMenu::Mouse, "Disable mouse", overrides.disable_mouse, |d, v| d.playlist.overrides.disable_mouse = v, cx))
            .child(self.override_choice(EditorMenu::Parallax, "Disable parallax", overrides.disable_parallax, |d, v| d.playlist.overrides.disable_parallax = v, cx))
            .child(self.override_choice(EditorMenu::Particles, "Disable particles", overrides.disable_particles, |d, v| d.playlist.overrides.disable_particles = v, cx))
            .children((count > 0).then(|| {
                button("override-reset", "Use global defaults", false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.edit_draft(|draft| draft.playlist.overrides = PlaylistOverrides::default(), cx);
                }))
            }))
    }

    fn transition_time(&self, playlist: &Playlist, cx: &mut Context<Self>) -> Div {
        let steps = ((MAX_MS - MIN_MS) / MS_STEP) as usize;
        let ms = playlist.transition_ms.clamp(MIN_MS, MAX_MS);
        let shell = cx.entity();
        let control = stepper(
            "transition-ms",
            0,
            (ms - MIN_MS) as f32 / (MAX_MS - MIN_MS) as f32,
            200.,
            steps,
            move |step, _, cx| {
                shell.update(cx, |this, cx| {
                    this.edit_draft(|draft| draft.playlist.transition_ms = MIN_MS + step as u32 * MS_STEP, cx)
                });
            },
            |_, _| {},
        );
        div().h(px(32.)).flex().items_center().gap_2().child(control).child(format!("{ms} ms"))
    }

    /// One on/off option of the playlist. A disabled one is dimmed and does nothing.
    fn option_switch(
        &self,
        index: usize,
        label: &'static str,
        value: bool,
        enabled: bool,
        toggle: fn(&mut Playlist),
        cx: &mut Context<Self>,
    ) -> Div {
        let control = switch(("playlist-option", index), value && enabled);
        let control = if enabled {
            control.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.edit_draft(|draft| toggle(&mut draft.playlist), cx);
            }))
        } else {
            control
        };
        div()
            .flex()
            .justify_between()
            .items_center()
            .gap_3()
            .when(!enabled, |row| row.opacity(0.45))
            .child(div().min_w_0().child(label))
            .child(control)
    }

    /// The panel on the right of the editor: how the playlist runs.
    pub(crate) fn playlist_options(&self, draft: &PlaylistDraft, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let playlist = &draft.playlist;
        let order = self.choice_menu(
            EditorMenu::Order,
            playlist.random,
            vec![(false, "Sequential"), (true, "Random")],
            CONTROL_W,
            |draft, random| draft.playlist.random = random,
            cx,
        );
        let transition = self.choice_menu(
            EditorMenu::Transition,
            playlist.transition,
            Transition::CHOICES.map(|transition| (transition, transition.label())).to_vec(),
            CONTROL_W,
            |draft, transition| draft.playlist.transition = transition,
            cx,
        );
        let time = playlist.transition.is_timed().then(|| field("Transition time", self.transition_time(playlist, cx)));
        // Why a chosen transition will not show here.
        let warning = crate::transitions::unavailable()
            .filter(|_| playlist.transition.uses_overlay())
            .map(|reason| div().text_xs().text_color(rgb(theme::amber())).child(reason));

        div()
            .id("playlist-panel")
            .w(px(PANEL_W))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded_xl()
            .bg(rgb(theme::card()))
            .border_1()
            .border_color(rgb(theme::line()))
            .child(field("Change every", self.interval_control(draft, window, cx)))
            .child(field("Order", order))
            .child(field("Transition", transition))
            .children(time)
            .children(warning)
            .child(self.option_switch(0, "Let videos finish", playlist.wait_for_video, true, |p| p.wait_for_video = !p.wait_for_video, cx))
            .child(self.option_switch(1, "Change while paused", playlist.change_while_paused, true, |p| p.change_while_paused = !p.change_while_paused, cx))
            .child(self.option_switch(2, "Always start with the first wallpaper", playlist.start_with_first, true, |p| p.start_with_first = !p.start_with_first, cx))
            .child(self.option_switch(3, "Show the first one at startup only", playlist.first_only_at_start, playlist.start_with_first, |p| p.first_only_at_start = !p.first_only_at_start, cx))
            .child(self.overrides_section(draft, cx))
    }
}
