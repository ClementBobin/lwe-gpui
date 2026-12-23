//! Screen capture on Wayland with `wlr-screencopy` (Hyprland, Sway and other wlroots
//! compositors; GNOME and KDE do not offer it).

use std::{
    fs::{File, OpenOptions},
    os::{fd::AsFd, unix::fs::FileExt},
    path::PathBuf,
};

use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_buffer, wl_output, wl_registry, wl_shm, wl_shm_pool},
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self as frame, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

use super::{Monitor, Picture, ROWS, sample_line, source_row};

/// What the compositor wants the buffer to look like.
#[derive(Clone, Copy, PartialEq)]
struct Shape {
    format: wl_shm::Format,
    width: u32,
    height: u32,
    stride: u32,
}

#[derive(Default)]
struct State {
    /// Names of the outputs, in the order they were bound.
    names: Vec<(usize, String)>,
    shape: Option<Shape>,
    upside_down: bool,
    transforms: Vec<(usize, wl_output::Transform)>,
    /// `Some(true)` once the frame is in the buffer, `Some(false)` when it failed.
    done: Option<bool>,
}

/// The shared memory the compositor writes frames into.
struct Buffer {
    file: File,
    path: PathBuf,
    pool: wl_shm_pool::WlShmPool,
    buffer: wl_buffer::WlBuffer,
    shape: Shape,
}

impl Drop for Buffer {
    fn drop(&mut self) {
        self.buffer.destroy();
        self.pool.destroy();
        let _ = std::fs::remove_file(&self.path);
    }
}

pub struct Capture {
    queue: EventQueue<State>,
    state: State,
    manager: ZwlrScreencopyManagerV1,
    shm: wl_shm::WlShm,
    output: wl_output::WlOutput,
    index: usize,
    buffer: Option<Buffer>,
}

impl Capture {
    pub fn open(monitor: &Monitor) -> Result<Self, String> {
        let failed = |error: String| format!("cannot reach Wayland: {error}");
        let conn = Connection::connect_to_env().map_err(|error| failed(error.to_string()))?;
        let (globals, mut queue) = registry_queue_init::<State>(&conn).map_err(|error| failed(error.to_string()))?;
        let handle = queue.handle();
        let manager: ZwlrScreencopyManagerV1 = globals.bind(&handle, 1..=1, ()).map_err(|_| {
            "this compositor does not allow screen capture (wlr-screencopy), so Ambilight cannot run".to_string()
        })?;
        let shm: wl_shm::WlShm = globals.bind(&handle, 1..=1, ()).map_err(|error| failed(error.to_string()))?;
        let outputs: Vec<wl_output::WlOutput> = globals.contents().with_list(|list| {
            list.iter()
                .filter(|global| global.interface == "wl_output")
                .enumerate()
                .map(|(i, global)| globals.registry().bind(global.name, global.version.min(4), &handle, i))
                .collect()
        });
        let mut state = State::default();
        queue.roundtrip(&mut state).map_err(|error| failed(error.to_string()))?;
        let index = state.names.iter().find(|(_, name)| *name == monitor.name).map_or(0, |&(i, _)| i);
        let output = outputs.into_iter().nth(index).ok_or("no monitor to capture")?;
        Ok(Self { queue, state, manager, shm, output, index, buffer: None })
    }

    pub fn grab(&mut self) -> Result<Picture, String> {
        let failed = |error: String| format!("cannot read the screen: {error}");
        let handle = self.queue.handle();
        self.state.shape = None;
        self.state.done = None;
        self.state.upside_down = false;
        let frame = self.manager.capture_output(0, &self.output, &handle, ());
        while self.state.shape.is_none() && self.state.done.is_none() {
            self.queue.blocking_dispatch(&mut self.state).map_err(|error| failed(error.to_string()))?;
        }
        let shape = self.state.shape.ok_or_else(|| failed("the compositor refused".into()))?;
        if self.buffer.as_ref().is_none_or(|buffer| buffer.shape != shape) {
            self.buffer = None;
            self.buffer = Some(new_buffer(&self.shm, shape, &handle).map_err(failed)?);
        }
        let Some(buffer) = self.buffer.as_ref() else { return Err(failed("no buffer".into())) };
        frame.copy(&buffer.buffer);
        while self.state.done.is_none() {
            self.queue.blocking_dispatch(&mut self.state).map_err(|error| failed(error.to_string()))?;
        }
        frame.destroy();
        if self.state.done != Some(true) {
            return Err(failed("the compositor could not copy the frame".into()));
        }

        let blue_first = matches!(shape.format, wl_shm::Format::Argb8888 | wl_shm::Format::Xrgb8888);
        let turn = self.state.transforms.iter().rev().find(|(i, _)| *i == self.index).map_or(wl_output::Transform::Normal, |t| t.1);
        if turn != wl_output::Transform::Normal {
            use wl_output::Transform as T;
            let mut pixels = Vec::new();
            for row in 0..ROWS {
                for column in 0..super::COLUMNS {
                    let (mut u, v) = ((column as f32 + 0.5) / super::COLUMNS as f32, (row as f32 + 0.5) / ROWS as f32);
                    if matches!(turn, T::Flipped | T::Flipped90 | T::Flipped180 | T::Flipped270) {
                        u = 1. - u;
                    }
                    let (x, y) = match turn {
                        T::_90 | T::Flipped90 => (v, 1. - u),
                        T::_180 | T::Flipped180 => (1. - u, 1. - v),
                        T::_270 | T::Flipped270 => (1. - v, u),
                        _ => (u, v),
                    };
                    let x = ((x * shape.width as f32) as u32).min(shape.width - 1);
                    let mut y = ((y * shape.height as f32) as u32).min(shape.height - 1);
                    if self.state.upside_down {
                        y = shape.height - 1 - y;
                    }
                    let mut p = [0u8; 4];
                    buffer.file.read_exact_at(&mut p, u64::from(y) * u64::from(shape.stride) + u64::from(x) * 4)
                        .map_err(|error| failed(error.to_string()))?;
                    pixels.push(if blue_first { [p[2], p[1], p[0]] } else { [p[0], p[1], p[2]] });
                }
            }
            return Ok(Picture { pixels });
        }
        let mut line = vec![0; shape.width as usize * 4];
        let mut pixels = Vec::new();
        for row in 0..ROWS {
            let mut y = source_row(row, shape.height);
            if self.state.upside_down {
                y = shape.height.saturating_sub(y + 1);
            }
            buffer
                .file
                .read_exact_at(&mut line, u64::from(y) * u64::from(shape.stride))
                .map_err(|error| failed(error.to_string()))?;
            sample_line(&line, shape.width, blue_first, &mut pixels);
        }
        Ok(Picture { pixels })
    }
}

fn new_buffer(shm: &wl_shm::WlShm, shape: Shape, handle: &QueueHandle<State>) -> Result<Buffer, String> {
    use wl_shm::Format::{Abgr8888, Argb8888, Xbgr8888, Xrgb8888};
    if !matches!(shape.format, Argb8888 | Xrgb8888 | Abgr8888 | Xbgr8888) {
        return Err(format!("unsupported screen format {:?}", shape.format));
    }
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).ok_or("XDG_RUNTIME_DIR is not set")?;
    let path = dir.join(format!("lwe-gpui-capture-{}", std::process::id()));
    let size = shape.stride * shape.height;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .map_err(|error| error.to_string())?;
    file.set_len(u64::from(size)).map_err(|error| error.to_string())?;
    let pool = shm.create_pool(file.as_fd(), size as i32, handle, ());
    let buffer = pool.create_buffer(
        0,
        shape.width as i32,
        shape.height as i32,
        shape.stride as i32,
        shape.format,
        handle,
        (),
    );
    Ok(Buffer { file, path, pool, buffer, shape })
}

impl Dispatch<ZwlrScreencopyFrameV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwlrScreencopyFrameV1,
        event: frame::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            frame::Event::Buffer { format: WEnum::Value(format), width, height, stride } => {
                state.shape = Some(Shape { format, width, height, stride });
            }
            frame::Event::Flags { flags: WEnum::Value(flags) } => {
                state.upside_down = flags.contains(frame::Flags::YInvert);
            }
            frame::Event::Ready { .. } => state.done = Some(true),
            frame::Event::Failed => state.done = Some(false),
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, usize> for State {
    fn event(
        state: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Geometry { transform: WEnum::Value(transform), .. } = event {
            state.transforms.push((*index, transform));
        } else if let wl_output::Event::Name { name } = event {
            state.names.push((*index, name));
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore wl_shm_pool::WlShmPool);
delegate_noop!(State: ignore wl_buffer::WlBuffer);
delegate_noop!(State: ZwlrScreencopyManagerV1);
