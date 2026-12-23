//! LED editor on the Displays page: mode, drag-and-drop placement and per-key colors.

use gpui::{AppContext as _, ClickEvent, Context, Div, Render, SharedString, Window, div, prelude::*, px, rgb};

use crate::{app::Shell, system::{keyboard_layout, led::hex}, theme, types::led::{Mode, Place}, ui::button};

const PALETTE: [&str; 8] = ["#ff0000", "#ff8000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff", "#ffffff"];
const PLACES: [Place; 6] = [Place::Around, Place::Top, Place::Bottom, Place::Left, Place::Right, Place::Off];

/// A device being dragged; also what follows the pointer.
#[derive(Clone)]
struct Device(SharedString);

impl Render for Device {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().px_2().py_1().rounded_md().bg(rgb(theme::raised())).text_color(rgb(theme::fg())).child(self.0.clone())
    }
}

fn number(color: &str) -> u32 {
    hex(color).map_or(0, |[r, g, b]| u32::from_be_bytes([0, r, g, b]))
}

impl Shell {
    fn leds_changed(&mut self, cx: &mut Context<Self>) {
        self.save_settings();
        self.resend_leds();
        cx.notify();
    }

    pub(crate) fn led_editor_card(&self, cx: &mut Context<Self>) -> Div {
        let s = &self.settings;
        let row = || div().flex().flex_wrap().gap_1();
        let modes = row().children(Mode::ALL.into_iter().enumerate().map(|(i, mode)| {
            button(("led-mode", i), mode.label(), s.led_mode == mode).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.settings.led_mode = mode;
                this.settings.led_enabled = true;
                this.settings.led_ambilight = true;
                this.leds_changed(cx);
            }))
        }));
        let names = self.leds.as_ref().map(|leds| leds.devices()).unwrap_or_default();
        let zones = row().children(PLACES.into_iter().enumerate().map(|(z, place)| {
            let here = names.iter().enumerate().filter(|(_, n)| s.led_places.get(*n).copied().unwrap_or_default() == place);
            div().id(("led-zone", z)).w(px(200.)).min_h(px(64.)).p_2().flex().flex_col().gap_1()
                .rounded_md().border_1().border_color(rgb(theme::line()))
                .drag_over::<Device>(|style, _, _, _| style.bg(rgb(theme::raised())))
                .on_drop(cx.listener(move |this, device: &Device, _, cx| {
                    this.settings.led_places.insert(device.0.to_string(), place);
                    this.leds_changed(cx);
                }))
                .child(place.label())
                .children(here.map(|(i, name)| {
                    div().id(("led-device", i)).px_2().rounded_md().cursor_pointer().bg(rgb(theme::raised()))
                        .child(name.clone())
                        .on_drag(Device(name.clone().into()), |device, _, _, cx| cx.new(|_| device.clone()))
                }))
        }));
        let palette = row().children(PALETTE.into_iter().enumerate().map(|(i, color)| {
            div().id(("led-color", i)).size(px(24.)).rounded_md().border_2().cursor_pointer()
                .border_color(rgb(if s.led_color == color { theme::fg() } else { theme::line() }))
                .bg(rgb(number(color)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.settings.led_color = color.to_string();
                    this.leds_changed(cx);
                }))
        }));
        // Click a key to paint it, click again to clear it.
        let keys = keyboard_layout::ROWS.iter().enumerate().map(|(y, line)| {
            // The comma key is written ",,," in the table.
            let mut names: Vec<&str> = line.split(',').filter(|k| !k.is_empty()).collect();
            if y == 4 { names.insert(8, ","); }
            row().children(names.into_iter().enumerate().map(|(x, key)| {
                let own = s.led_keys.get(key);
                let short = key.replace("Number Pad", "Num").replace("Left ", "L ").replace("Right ", "R ");
                div().id(("led-key", y * 100 + x)).px_1().min_w(px(28.)).h(px(28.)).flex().items_center().justify_center()
                    .text_xs().rounded_md().border_2().cursor_pointer()
                    .border_color(rgb(own.map_or(theme::line(), |c| number(c))))
                    .child(short)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let brush = this.settings.led_color.clone();
                        if this.settings.led_keys.get(key) == Some(&brush) {
                            this.settings.led_keys.remove(key);
                        } else {
                            this.settings.led_keys.insert(key.to_string(), brush);
                        }
                        this.settings.led_mode = Mode::Pattern;
                        this.settings.led_enabled = true;
                        this.settings.led_ambilight = true;
                        this.leds_changed(cx);
                    }))
            }))
        });
        let pattern = s.led_pattern;
        div().flex().flex_col().gap_2().p_4().rounded_lg().bg(rgb(theme::card()))
            .child("LED editor")
            .child(modes)
            .child("Drag a device onto a place (used by Zone; Off works in every mode)")
            .child(zones)
            .child("Color")
            .child(palette)
            .child(row().child(button("led-pattern", pattern.label(), false).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.settings.led_pattern = pattern.next();
                this.leds_changed(cx);
            }))))
            .children(keys)
    }
}
