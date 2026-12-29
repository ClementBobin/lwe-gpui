//! The keys that work anywhere in the window.

use gpui::{Context, KeyDownEvent, Window, point, px};

use crate::{app::Shell, types::Page};

/// How far PageUp and PageDown scroll.
const SCROLL_STEP: f32 = 320.;

impl Shell {
    /// Shows a page, from the sidebar or the keyboard.
    pub(crate) fn go_to(&mut self, page: Page, cx: &mut Context<Self>) {
        if page != self.page {
            self.page_from = self.page;
            self.entered = std::time::Instant::now();
        }
        self.page = page;
        self.popup = None;
        self.filters_open = false;
        self.show_logs = false;
        // The hidden view does not stay open behind your back.
        if self.view_hidden {
            self.show_hidden(false);
        }
        if page == Page::Workshop && !self.workshop.loaded {
            self.fetch_workshop(cx);
        }
        cx.notify();
    }

    pub(crate) fn on_window_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let control = event.keystroke.modifiers.control;
        match key {
            "tab" => self.move_focus(event.keystroke.modifiers.shift, window, cx),
            "escape" => self.close_top(window, cx),
            "f" if control && self.page == Page::Installed => window.focus(&self.search_focus, cx),
            "1" | "2" | "3" | "4" | "5" if control => {
                let index = key.parse::<usize>().unwrap_or(1) - 1;
                self.go_to(Page::ALL[index], cx);
                window.focus(&self.root_focus, cx);
            }
            "pageup" => self.scroll_by(SCROLL_STEP, cx),
            "pagedown" => self.scroll_by(-SCROLL_STEP, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Tab and Shift+Tab. An open menu or window keeps the focus inside itself.
    fn move_focus(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let trapped = self.popup.is_some() || self.show_logs;
        // Bounded, in case the menu has nothing to stop on.
        for _ in 0..500 {
            if back {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
            if !trapped || self.popup_focus.contains_focused(window, cx) {
                break;
            }
        }
    }

    /// Escape closes one thing at a time, the one on top first.
    fn close_top(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.uninstall_armed = None;
        if self.popup.is_some() {
            self.popup = None;
        } else if self.show_logs {
            self.show_logs = false;
        } else if self.filters_open {
            self.filters_open = false;
        } else if self.page == Page::Installed && self.selected.is_some() {
            self.selected = None;
            self.menu = None;
            window.focus(&self.grid_focus, cx);
        } else if self.page == Page::Workshop && self.workshop.selected.is_some() {
            self.workshop.selected = None;
            window.focus(&self.root_focus, cx);
        } else if self.page == Page::Installed && self.multi_select {
            self.multi_select = false;
            self.checked.clear();
        } else if self.page == Page::Installed && self.view_hidden {
            self.show_hidden(false);
        } else {
            window.focus(&self.root_focus, cx);
        }
        cx.notify();
    }

    /// Scrolls the panel that has the focus, or the page.
    fn scroll_by(&mut self, amount: f32, cx: &mut Context<Self>) {
        let details_open = match self.page {
            Page::Installed => self.selected.is_some(),
            Page::Workshop => self.workshop.selected.is_some(),
            _ => false,
        };
        let handle = match self.page {
            _ if details_open => &self.details_scroll,
            Page::Workshop => &self.workshop_scroll,
            Page::Settings => &self.settings_scroll,
            _ => return,
        };
        let offset = handle.offset();
        let lowest = handle.max_offset();
        let y = (offset.y + px(amount)).min(px(0.)).max(-lowest.y);
        handle.set_offset(point(offset.x, y));
        cx.notify();
    }
}
