//! Wayland monitors through `wl_output` and `xdg-output-unstable-v1`.
//!
//! `xdg-output` gives the connector name (`DP-2`) and the logical position and size, which is
//! what `linux-wallpaperengine` uses to place its layer-shell surfaces. Compositors without it
//! still work if `wl_output` is version 4 or later (it has a name event too).

use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_output::{self, WlOutput},
        wl_registry::WlRegistry,
    },
};
use wayland_protocols::xdg::xdg_output::zv1::client::{
    zxdg_output_manager_v1::ZxdgOutputManagerV1,
    zxdg_output_v1::{self, ZxdgOutputV1},
};

use crate::types::Display;

#[derive(Default)]
struct Output {
    name: Option<String>,
    /// From `wl_output`: position in compositor space, and the current mode in pixels.
    geometry: (i32, i32),
    mode: (i32, i32),
    /// From `xdg-output`: position and size in logical (scaled) pixels.
    logical_position: Option<(i32, i32)>,
    logical_size: Option<(i32, i32)>,
}

#[derive(Default)]
struct State {
    outputs: Vec<Output>,
}

pub fn detect() -> Option<Vec<Display>> {
    let conn = Connection::connect_to_env().ok()?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn).ok()?;
    let qh = queue.handle();
    let mut state = State::default();

    // One wl_output per monitor; the user data is its index in `state.outputs`.
    let wl_outputs: Vec<WlOutput> = globals.contents().with_list(|list| {
        list.iter()
            .filter(|global| global.interface == "wl_output")
            .map(|global| (global.name, global.version))
            .collect::<Vec<_>>()
    })
    .into_iter()
    .enumerate()
    .map(|(index, (name, version))| {
        state.outputs.push(Output::default());
        globals.registry().bind::<WlOutput, _, _>(name, version.min(4), &qh, index)
    })
    .collect();
    if wl_outputs.is_empty() {
        return None;
    }
    queue.roundtrip(&mut state).ok()?;

    // Optional, but it is where the logical layout and the connector names come from.
    if let Ok(manager) = globals.bind::<ZxdgOutputManagerV1, _, _>(&qh, 1..=3, ()) {
        let _xdg_outputs: Vec<ZxdgOutputV1> = wl_outputs
            .iter()
            .enumerate()
            .map(|(index, output)| manager.get_xdg_output(output, &qh, index))
            .collect();
        queue.roundtrip(&mut state).ok()?;
    }

    let found: Vec<Display> = state
        .outputs
        .iter()
        .enumerate()
        .filter_map(|(index, output)| {
            let name = output.name.clone()?;
            let (x, y) = output.logical_position.unwrap_or(output.geometry);
            let (width, height) = output.logical_size.unwrap_or(output.mode);
            if width <= 0 || height <= 0 {
                return None;
            }
            Some(Display {
                name,
                width: width as u32,
                height: height as u32,
                x,
                y,
                // Wayland has no primary monitor; the first one stands in for it.
                primary: index == 0,
            })
        })
        .collect();
    Some(found)
}

impl Dispatch<WlOutput, usize> for State {
    fn event(
        state: &mut Self,
        _: &WlOutput,
        event: wl_output::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let output = &mut state.outputs[*index];
        match event {
            wl_output::Event::Geometry { x, y, .. } => output.geometry = (x, y),
            wl_output::Event::Mode { flags, width, height, .. } => {
                let current = flags
                    .into_result()
                    .is_ok_and(|flags| flags.contains(wl_output::Mode::Current));
                if current {
                    output.mode = (width, height);
                }
            }
            // xdg-output's name wins when both are sent, so only fill the gap.
            wl_output::Event::Name { name } => {
                output.name.get_or_insert(name);
            }
            _ => {}
        }
    }
}

impl Dispatch<ZxdgOutputV1, usize> for State {
    fn event(
        state: &mut Self,
        _: &ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let output = &mut state.outputs[*index];
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => output.logical_position = Some((x, y)),
            zxdg_output_v1::Event::LogicalSize { width, height } => output.logical_size = Some((width, height)),
            zxdg_output_v1::Event::Name { name } => output.name = Some(name),
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as wayland_client::Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Monitors plugged in later are picked up by the Refresh button.
    }
}

delegate_noop!(State: ZxdgOutputManagerV1);
