//! An app that takes one seat only, the last it sees (as Zed does), for the
//! e2e run: one window, and a line in the file it is given for each pointer
//! press, release, scroll and key from that seat (`button`, `release`,
//! `axis`, `key CODE mods MASK`, with the modifiers it was told are held). With `fixed` after the
//! file, one size only (400x300), so it floats like a dialog. With `inhibit`, its window keeps idle
//! off (`zwp_idle_inhibitor_v1`), as a video player does.

use std::{fs::File, io::Write, os::fd::AsFd};

use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_keyboard::{self, WlKeyboard},
        wl_pointer::{self, WlPointer},
        wl_registry::WlRegistry,
        wl_seat::WlSeat,
        wl_shm::{self, WlShm},
        wl_shm_pool::WlShmPool,
        wl_surface::WlSurface,
    },
};
use wayland_protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1, zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1,
};
use wayland_protocols::xdg::shell::client::{
    xdg_surface::{self, XdgSurface},
    xdg_toplevel::{self, XdgToplevel},
    xdg_wm_base::{self, XdgWmBase},
};

struct App {
    log: File,
    shm: WlShm,
    surface: WlSurface,
    size: (i32, i32),
    mods: u32,
    fixed: bool,
}

impl App {
    /// A line in the log, written whole (a reader never sees half of one).
    fn note(&mut self, line: &str) {
        self.log.write_all(format!("{line}\n").as_bytes()).unwrap();
    }
}

fn main() {
    let log = File::create(std::env::args().nth(1).expect("usage: one_seat LOG")).unwrap();
    let conn = Connection::connect_to_env().unwrap();
    let (globals, mut queue) = registry_queue_init::<App>(&conn).unwrap();
    let qh = queue.handle();
    let compositor: WlCompositor = globals.bind(&qh, 4..=6, ()).unwrap();
    let shm: WlShm = globals.bind(&qh, 1..=1, ()).unwrap();
    let wm_base: XdgWmBase = globals.bind(&qh, 1..=1, ()).unwrap();
    let last = globals.contents().clone_list().into_iter().rfind(|g| g.interface == "wl_seat").expect("a seat");
    let seat: WlSeat = globals.registry().bind(last.name, 5, &qh, ());
    seat.get_pointer(&qh, ());
    seat.get_keyboard(&qh, ());
    let surface = compositor.create_surface(&qh, ());
    let xdg = wm_base.get_xdg_surface(&surface, &qh, ());
    let toplevel = xdg.get_toplevel(&qh, ());
    toplevel.set_app_id("one-seat".into());
    let fixed = std::env::args().skip(2).any(|a| a == "fixed");
    if std::env::args().skip(2).any(|a| a == "inhibit") {
        let manager: ZwpIdleInhibitManagerV1 = globals.bind(&qh, 1..=1, ()).unwrap();
        manager.create_inhibitor(&surface, &qh, ());
    }
    if fixed {
        toplevel.set_min_size(400, 300);
        toplevel.set_max_size(400, 300);
    }
    surface.commit();
    let mut app = App { log, shm, surface, size: (400, 300), mods: 0, fixed };
    loop {
        queue.blocking_dispatch(&mut app).unwrap();
    }
}

impl Dispatch<XdgSurface, ()> for App {
    fn event(
        app: &mut Self,
        xdg: &XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let xdg_surface::Event::Configure { serial } = event else { return };
        xdg.ack_configure(serial);
        let (w, h) = app.size;
        let file = tempfile();
        file.set_len((w * h * 4) as u64).unwrap();
        let pool = app.shm.create_pool(file.as_fd(), w * h * 4, qh, ());
        let buffer = pool.create_buffer(0, w, h, w * 4, wl_shm::Format::Xrgb8888, qh, ());
        pool.destroy();
        app.surface.attach(Some(&buffer), 0, 0);
        app.surface.damage_buffer(0, 0, w, h);
        app.surface.commit();
    }
}

/// An unlinked file in the runtime dir, for a buffer (black: zeros).
fn tempfile() -> File {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap();
    let path = format!("{dir}/one-seat-{}", std::process::id());
    let file = File::options().read(true).write(true).create(true).truncate(true).open(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    file
}

impl Dispatch<XdgToplevel, ()> for App {
    fn event(
        app: &mut Self,
        _: &XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_toplevel::Event::Configure { width, height, .. } = event
            && !app.fixed
            && width > 0
            && height > 0
        {
            app.size = (width, height);
        }
    }
}

impl Dispatch<XdgWmBase, ()> for App {
    fn event(_: &mut Self, base: &XdgWmBase, event: xdg_wm_base::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            base.pong(serial);
        }
    }
}

impl Dispatch<WlPointer, ()> for App {
    fn event(app: &mut Self, _: &WlPointer, event: wl_pointer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_pointer::Event::Button { state: WEnum::Value(wl_pointer::ButtonState::Pressed), .. } => {
                app.note("button");
            }
            wl_pointer::Event::Button { state: WEnum::Value(wl_pointer::ButtonState::Released), .. } => {
                app.note("release");
            }
            wl_pointer::Event::Axis { .. } => app.note("axis"),
            _ => {}
        }
    }
}

impl Dispatch<WlKeyboard, ()> for App {
    fn event(app: &mut Self, _: &WlKeyboard, event: wl_keyboard::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_keyboard::Event::Modifiers { mods_depressed, mods_latched, mods_locked, .. } => {
                app.mods = mods_depressed | mods_latched | mods_locked;
            }
            wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Pressed), .. } => {
                app.note(&format!("key {key} mods {}", app.mods));
            }
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for App {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wayland_client::protocol::wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(App: ignore WlCompositor);
delegate_noop!(App: ignore WlShm);
delegate_noop!(App: ignore WlShmPool);
delegate_noop!(App: ignore WlBuffer);
delegate_noop!(App: ignore WlSurface);
delegate_noop!(App: ignore WlSeat);
delegate_noop!(App: ignore ZwpIdleInhibitManagerV1);
delegate_noop!(App: ignore ZwpIdleInhibitorV1);
