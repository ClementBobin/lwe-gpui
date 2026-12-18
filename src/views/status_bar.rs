use gpui::{Div, div, prelude::*, px, rgb};

use crate::{app::Shell, theme};

impl Shell {
    pub(crate) fn status_bar(&self) -> Div {
        div()
            .h(px(34.))
            .flex_none()
            .flex()
            .items_center()
            .px_3()
            .border_t_1()
            .border_color(rgb(theme::LINE))
            .text_color(rgb(theme::MUTED))
            .child(self.status.clone())
    }
}
