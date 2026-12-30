//! Choosing a theme file in Settings.

use gpui::{px, ClickEvent, Context, Div, div, prelude::*, rgb};

use crate::{
    app::Shell,
    system::themes,
    theme,
    ui::{button, ghost_button},
};

impl Shell {
    /// Reads the theme folder again and puts the chosen theme in use. A theme that cannot be
    /// read leaves the built-in look and says why.
    pub(crate) fn load_theme(&mut self) {
        self.theme_names = themes::list();
        let name = &self.settings.theme_file;
        let loaded = (!name.is_empty()).then(|| themes::load(name));
        self.theme_error = loaded.as_ref().and_then(|theme| theme.as_ref().err()).map(|error| format!("{name}: {error}"));
        theme::set_custom(loaded.and_then(Result::ok));
    }

    fn choose_theme(&mut self, name: String, cx: &mut Context<Self>) {
        self.settings.theme_file = name;
        self.save_settings();
        self.load_theme();
        cx.notify();
    }

    /// "Theme file": Default and one button per file, with Reload for a file being edited.
    pub(crate) fn theme_file_row(&self, cx: &mut Context<Self>) -> Div {
        let chosen = &self.settings.theme_file;
        let names = std::iter::once(String::new()).chain(self.theme_names.iter().cloned());
        let choices: Vec<_> = names
            .enumerate()
            .map(|(i, name)| {
                let label = if name.is_empty() { "Default".to_string() } else { name.clone() };
                let on = name == *chosen;
                button(("theme-file", i), label, on)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.choose_theme(name.clone(), cx)))
            })
            .collect();
        let example = (!self.theme_names.iter().any(|name| name == "nord")).then(|| {
            ghost_button("theme-example", "plus", "Add Nord example").on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    match themes::add_example() {
                        Ok(()) => this.choose_theme("nord".to_string(), cx),
                        Err(error) => this.theme_error = Some(error),
                    }
                    cx.notify();
                },
            ))
        });
        let reload = ghost_button("theme-reload", "refresh", "Reload").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.load_theme();
            cx.notify();
        }));
        let note = match &self.theme_error {
            Some(error) => div().text_color(rgb(theme::red_text())).child(error.clone()),
            None => div()
                .text_color(rgb(theme::muted()))
                .child(format!("Put .json theme files in {}. The layout stays your choice.", themes::folder().display())),
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .pt(px(10.))
            .border_t_1()
            .border_color(rgb(theme::line()))
            .child(Self::group_title("palette", "Theme file"))
            .child(div().flex().flex_wrap().gap_1().children(choices))
            .child(div().flex().flex_wrap().gap_1().children(example).child(reload))
            .child(note.text_xs())
    }
}
