//! Wayland protocol handlers: seats and selections, surfaces (a toplevel
//! joins the layout with its first buffer), the xdg shell, the clipboards,
//! idle notify and idle inhibit.

use smithay::{
    backend::renderer::utils::on_commit_buffer_handler,
    desktop::{
        PopupKeyboardGrab, PopupKind, PopupPointerGrab, PopupUngrabStrategy, Window, find_popup_root_surface,
        get_popup_toplevel_coords, layer_map_for_output,
    },
    input::{
        Seat, SeatHandler, SeatState,
        dnd::{DnDGrab, DndGrabHandler, GrabType, Source},
        pointer::{CursorImageStatus, Focus},
    },
    reexports::calloop::timer::{TimeoutAction, Timer},
    reexports::wayland_server::{
        Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
        backend::ClientId,
        protocol::{wl_buffer, wl_output::WlOutput, wl_seat, wl_surface::WlSurface},
    },
    utils::{Rectangle, Serial},
    wayland::{
        buffer::BufferHandler,
        compositor::{
            BufferAssignment, CompositorClientState, CompositorHandler, CompositorState, SurfaceAttributes,
            add_blocker, add_pre_commit_hook, get_parent, is_sync_subsurface, with_states,
        },
        dmabuf::get_dmabuf,
        idle_inhibit::{IdleInhibitHandler, IdleInhibitManagerState},
        idle_notify::{IdleNotifierHandler, IdleNotifierState},
        output::OutputHandler,
        pointer_constraints::PointerConstraintsHandler,
        selection::{
            SelectionHandler,
            data_device::{DataDeviceHandler, DataDeviceState, WaylandDndGrabHandler, set_data_device_focus},
            ext_data_control::{self, DataControlHandler as ExtDataControlHandler},
            primary_selection::{PrimarySelectionHandler, PrimarySelectionState, set_primary_focus},
            wlr_data_control::{self, DataControlHandler as WlrDataControlHandler},
        },
        shell::xdg::{PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState},
        shm::{ShmHandler, ShmState},
    },
};

use crate::state::{ClientState, State, WorkspaceId, is_mapped};

impl SeatHandler for State {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<State> {
        &mut self.seats.state
    }

    /// The app under a seat's pointer sets its cursor.
    fn cursor_image(&mut self, seat: &Seat<Self>, image: CursorImageStatus) {
        if let Some(data) = self.seats.list.iter_mut().find(|s| &s.seat == seat) {
            data.cursor = image;
        }
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let dh = &self.display_handle;
        let client = focused.and_then(|s| dh.get_client(s.id()).ok());
        set_data_device_focus(dh, seat, client.clone());
        set_primary_focus(dh, seat, client);
    }
}

impl PointerConstraintsHandler for State {}

/// Tablets aren't routed yet; the trait is what `cursor-shape` needs.
impl smithay::input::tablet::TabletSeatHandler for State {
    type ToolFocus = WlSurface;
}

impl SelectionHandler for State {
    type SelectionUserData = ();
}

impl DataDeviceHandler for State {
    fn data_device_state(&mut self) -> &mut DataDeviceState {
        &mut self.data_device_state
    }
}

impl DndGrabHandler for State {}

impl WaylandDndGrabHandler for State {
    fn dnd_requested<S: Source>(
        &mut self,
        source: S,
        _icon: Option<WlSurface>,
        seat: Seat<Self>,
        serial: Serial,
        type_: GrabType,
    ) {
        match type_ {
            GrabType::Pointer => {
                let pointer = seat.get_pointer().unwrap();
                let Some(start) = pointer.grab_start_data() else { return source.cancel() };
                let grab = DnDGrab::new_pointer(&self.display_handle, start, source, seat);
                pointer.set_grab(self, grab, serial, Focus::Keep);
            }
            GrabType::Touch => source.cancel(),
        }
    }
}

impl OutputHandler for State {}

impl CompositorHandler for State {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().unwrap().compositor_state
    }

    fn new_surface(&mut self, surface: &WlSurface) {
        // Implicit dma-buf fences must finish before the commit becomes visible.
        // Follow Smithay Anvil/niri: wait through calloop, never in the renderer.
        add_pre_commit_hook::<Self, _>(surface, |state, _, surface| {
            let dmabuf = with_states(surface, |data| {
                data.cached_state.get::<SurfaceAttributes>().pending().buffer.as_ref().and_then(|buffer| match buffer {
                    BufferAssignment::NewBuffer(buffer) => get_dmabuf(buffer).cloned().ok(),
                    _ => None,
                })
            });
            if let Some(dmabuf) = dmabuf
                && let Ok((blocker, source)) = dmabuf.generate_blocker(smithay::reexports::calloop::Interest::READ)
                && let Some(client) = surface.client()
                && state
                    .loop_handle
                    .insert_source(source, move |_, _, state| {
                        let dh = state.display_handle.clone();
                        state.client_compositor_state(&client).blocker_cleared(state, &dh);
                        Ok(())
                    })
                    .is_ok()
            {
                add_blocker(surface, blocker);
            }
        });
    }

    fn commit(&mut self, surface: &WlSurface) {
        self.committed_at.get_or_insert_with(std::time::Instant::now);
        if let Some(redraw) = &self.redraw {
            redraw.ping();
        }
        on_commit_buffer_handler::<Self>(surface);
        if self.layer_commit(surface) {
            return;
        }
        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
            if let Some(i) = self.unmapped.iter().position(|w| w.toplevel().is_some_and(|t| t.wl_surface() == &root)) {
                let window = self.unmapped[i].clone();
                window.on_commit();
                let toplevel = window.toplevel().unwrap();
                if is_mapped(&root) {
                    // Its first buffer: it joins the layout.
                    self.unmapped.remove(i);
                    self.add_window(window);
                } else if !toplevel.is_initial_configure_sent() {
                    // The first commit asks for a configure, with the size
                    // it will get in the layout; one floating over its
                    // parent (a dialog) picks its own.
                    if self.parent_of(&window).is_none() {
                        let ws = self.seats[self.home_seat(&window)].workspace;
                        let size = self.workspaces[&ws].new_column_size();
                        toplevel.with_pending_state(|s| s.size = Some(size));
                    }
                    toplevel.send_configure();
                }
            } else if let Some(window) = self.window_for_surface(&root) {
                window.on_commit();
                self.update_toplevel(&window);
                self.size_dialog(&window);
                if !is_mapped(&root) {
                    // A null buffer unmaps it: out of the layout until it
                    // shows something again, after a new initial configure.
                    self.remove_window(&window);
                    self.unmapped.push(window);
                }
            }
        }

        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(popup)) = self.popups.find_popup(surface)
            && !popup.is_initial_configure_sent()
        {
            popup.send_configure().expect("initial configure failed");
        }
    }
}

impl BufferHandler for State {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl ShmHandler for State {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl XdgShellHandler for State {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    // A window that shows already and gets a parent (a portal's dialog,
    // through xdg-foreign) becomes that parent's dialog.
    fn parent_changed(&mut self, surface: ToplevelSurface) {
        if let Some(window) = self.window_for_surface(surface.wl_surface())
            && self.parent_of(&window).is_some()
            && self.workspace_of(&window).is_some_and(|ws| !self.workspaces[&ws].is_floating(&window))
        {
            self.remove_window(&window);
            self.add_window(window);
        }
    }

    // It joins the layout with its first buffer (see `commit`).
    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        self.unmapped.push(Window::new_wayland_window(surface));
    }

    /// Full screen on the screen its column is on, whichever it names: a
    /// window belongs to its workspace. Asked before it shows, it is
    /// noted and done when it joins the layout (`add_window`).
    fn fullscreen_request(&mut self, surface: ToplevelSurface, _output: Option<WlOutput>) {
        self.fullscreen_request_for(&surface, true);
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        self.fullscreen_request_for(&surface, false);
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        self.unmapped.retain(|w| w.toplevel().is_some_and(|t| t != &surface));
        if let Some(window) = self.window_for_surface(surface.wl_surface()) {
            self.remove_window(&window);
        }
    }

    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        self.unconstrain_popup(&surface);
        let _ = self.popups.track_popup(PopupKind::Xdg(surface));
    }

    fn reposition_request(&mut self, surface: PopupSurface, positioner: PositionerState, token: u32) {
        surface.with_pending_state(|state| {
            state.geometry = positioner.get_geometry();
            state.positioner = positioner;
        });
        self.unconstrain_popup(&surface);
        surface.send_repositioned(token);
    }

    /// A menu takes the pointer and keyboard of the seat it was opened
    /// with, and only that seat's: a click outside it closes it, the other
    /// seats carry on. The client names a seat, but GTK 4 names its first
    /// (the user's) whichever seat clicked. So in an app an agent seat
    /// started (the only apps that see two seats), the grab is that seat's
    /// while it works there; else the named seat's, or failing that one that
    /// works in the app.
    fn grab(&mut self, surface: PopupSurface, seat: wl_seat::WlSeat, serial: Serial) {
        let Some(named) = Seat::<State>::from_resource(&seat) else { return };
        let kind = PopupKind::Xdg(surface);
        let Ok(root) = find_popup_root_surface(&kind) else { return };
        let client = root.client();
        let works_in = |s: &Seat<State>| {
            let ours = |f: Option<WlSurface>| f.is_some_and(|f| f.client() == client);
            ours(s.get_pointer().and_then(|p| p.current_focus()))
                || ours(s.get_keyboard().and_then(|k| k.current_focus()))
        };
        let launcher = self.launcher_of(&root).map(|i| self.seats[i].seat.clone()).filter(|s| *s != named);
        let seat = match launcher {
            Some(launcher) if works_in(&launcher) => launcher,
            _ if works_in(&named) => named,
            _ => self.seats.list.iter().map(|s| s.seat.clone()).find(|s| works_in(s)).unwrap_or(named),
        };
        // Only for popups of what is laid out: a window or a layer surface.
        if self.window_for_surface(&root).is_none() && self.layer_of(&root).is_none() {
            return;
        }
        let Ok(mut grab) = self.popups.grab_popup(root, kind, &seat, serial) else { return };
        // Granted only for the click or key that opened it, or to a popup
        // nested in a grabbing one.
        let earlier = grab.previous_serial();
        if let Some(keyboard) = seat.get_keyboard() {
            if keyboard.is_grabbed() && !(keyboard.has_grab(serial) || keyboard.has_grab(earlier.unwrap_or(serial))) {
                grab.ungrab(PopupUngrabStrategy::All);
                return;
            }
            keyboard.set_focus(self, grab.current_grab(), serial);
            keyboard.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        }
        if let Some(pointer) = seat.get_pointer() {
            if pointer.is_grabbed()
                && !(pointer.has_grab(serial) || pointer.has_grab(earlier.unwrap_or_else(|| grab.serial())))
            {
                grab.ungrab(PopupUngrabStrategy::All);
                return;
            }
            pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
        }
        if let Some(i) = self.seats.list.iter().position(|s| s.seat == seat) {
            self.seats.list[i].menu = Some(grab);
        }
    }
}

impl State {
    /// Keep a popup on screen: in its window's workspace, where the window
    /// is headed, or on its layer surface's screen.
    pub(crate) fn unconstrain_popup(&self, popup: &PopupSurface) {
        let kind = PopupKind::Xdg(popup.clone());
        let Ok(root) = find_popup_root_surface(&kind) else { return };
        let (origin, size) = if let Some(window) = self.window_for_surface(&root) {
            let (Some(at), Some(ws)) = (self.target_location(&window), self.workspace_of(&window)) else { return };
            (at, self.workspaces[&ws].size())
        } else if let Some((id, layer)) = self.layer_of(&root) {
            let Some(geometry) = layer_map_for_output(&self.screens[&id].output).layer_geometry(&layer) else { return };
            (geometry.loc, self.screens[&id].size())
        } else {
            return;
        };
        let mut target = Rectangle::from_size(size);
        target.loc -= get_popup_toplevel_coords(&kind) + origin;
        popup.with_pending_state(|state| {
            state.geometry = state.positioner.get_unconstrained_geometry(target);
        });
    }

    fn fullscreen_request_for(&mut self, surface: &ToplevelSurface, on: bool) {
        // An agent seat's window: full screen in its own place.
        if self.launcher_of(surface.wl_surface()).is_some_and(|seat| seat > 0) {
            let window = self
                .window_for_surface(surface.wl_surface())
                .or_else(|| self.unmapped.iter().find(|w| w.toplevel().is_some_and(|t| t == surface)).cloned());
            if let Some(window) = window {
                crate::layout::set_windowed_fullscreen(&window, on);
            }
            surface.with_pending_state(|s| crate::layout::set_fullscreen_state(&mut s.states, on));
            if surface.is_initial_configure_sent() {
                surface.send_configure();
            }
            return;
        }
        match self.window_for_surface(surface.wl_surface()) {
            Some(window) => self.set_fullscreen(&window, Some(on), None),
            None => surface.with_pending_state(|s| crate::layout::set_fullscreen_state(&mut s.states, on)),
        }
        // A configure answers it, changed or not.
        if surface.is_initial_configure_sent() {
            surface.send_configure();
        }
    }
}

/// Every surface draws at 1×, as wm renders.
impl smithay::wayland::fractional_scale::FractionalScaleHandler for State {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        smithay::wayland::compositor::with_states(&surface, |states| {
            smithay::wayland::fractional_scale::with_fractional_scale(states, |scale| scale.set_preferred_scale(1.0));
        });
    }
}

impl smithay::wayland::xdg_foreign::XdgForeignHandler for State {
    fn xdg_foreign_state(&mut self) -> &mut smithay::wayland::xdg_foreign::XdgForeignState {
        &mut self.foreign
    }
}

// smithay's `delegate_dispatch2!`, expanded so `can_view` can also hide a
// seat: a client seat 0 (the user) launched sees only seat 0's wl_seat,
// and one another seat (an agent) launched sees that seat's and seat 0's, so
// the user can work in an agent's apps too, but an agent never in the user's.
// A client no seat launched (D-Bus or systemd started it) is the user's.
// Apps that take every seat (Qt, GTK 4) get both seats' input; apps that keep
// a single one take the user's if they keep the first (Electron, Chromium)
// and the agent's if they keep the last (Zed), and then the user's input
// reaches them through the agent's seat (`State::carrier`).
impl<I, U> Dispatch<I, U> for State
where
    I: Resource,
    U: smithay::wayland::Dispatch2<I, State>,
{
    fn request(
        state: &mut Self,
        client: &Client,
        resource: &I,
        request: I::Request,
        data: &U,
        dhandle: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        data.request(state, client, resource, request, dhandle, data_init);
    }

    fn destroyed(state: &mut Self, client: ClientId, resource: &I, data: &U) {
        data.destroyed(state, client, resource);
    }
}

impl<I, U> GlobalDispatch<I, U> for State
where
    I: Resource,
    U: smithay::wayland::GlobalDispatch2<I, State> + 'static,
{
    fn bind(
        state: &mut Self,
        dhandle: &DisplayHandle,
        client: &Client,
        resource: New<I>,
        data: &U,
        data_init: &mut DataInit<'_, Self>,
    ) {
        data.bind(state, dhandle, client, resource, data_init);
    }

    fn can_view(client: Client, data: &U) -> bool {
        data.can_view(&client) && seat_visible(&client, data)
    }
}

/// Whether `data`, if a wl_seat global's, is for the seat that launched
/// `client` (seat 0, for a client none launched) or for seat 0; any seat's,
/// for the desktop portal (see `shares_seats`). smithay keeps a seat
/// global's seat private but prints its name, `seat<N>` (see `Seats::add`).
fn seat_visible<U: 'static>(client: &Client, data: &U) -> bool {
    let Some(seat) = (data as &dyn std::any::Any).downcast_ref::<smithay::wayland::seat::SeatGlobalData<State>>()
    else {
        return true;
    };
    let Some(state) = client.get_data::<ClientState>() else { return true };
    if state.app.get().and_then(|a| a.as_ref()).is_some_and(|a| shares_seats(&a.command)) {
        return true;
    }
    let home = state.seat.get().copied().flatten().unwrap_or(0);
    let debug = format!("{seat:?}");
    let index = debug.split_once("name: \"seat").and_then(|(_, rest)| rest[..rest.find('"')?].parse::<usize>().ok());
    index.is_none_or(|index| index == home || index == 0)
}

/// Whether a client running `command` takes every seat's input: the desktop
/// portal's backends (`xdg-desktop-portal-gtk`), whose file choosers and
/// other dialogs answer apps of every seat, over the window that asked
/// (xdg-foreign), so the seat that focuses that window answers them. One
/// confined to its workspace (`ai_workspace`) reaches only the dialogs over
/// its own windows.
pub fn shares_seats(command: &[String]) -> bool {
    command
        .first()
        .and_then(|program| std::path::Path::new(program).file_name())
        .is_some_and(|name| name.to_string_lossy().starts_with("xdg-desktop-portal"))
}

// The clipboard and the primary selection (select, then middle-click),
// each seat's own: what one seat copies, another doesn't paste. Clipboard
// tools (`wl-copy`, `wl-paste --watch cliphist store`) reach a seat's
// clipboard and selection with no window of their own, through data
// control (`wlr-data-control` and `ext-data-control`); `wl-paste` takes the
// first seat unless given `--seat`.

pub struct Clipboard {
    pub primary: PrimarySelectionState,
    pub wlr: wlr_data_control::DataControlState,
    pub ext: ext_data_control::DataControlState,
}

impl Clipboard {
    pub fn new(dh: &DisplayHandle) -> Self {
        let primary = PrimarySelectionState::new::<State>(dh);
        let wlr = wlr_data_control::DataControlState::new::<State, _>(dh, Some(&primary), |_| true);
        let ext = ext_data_control::DataControlState::new::<State, _>(dh, Some(&primary), |_| true);
        Self { primary, wlr, ext }
    }
}

impl PrimarySelectionHandler for State {
    fn primary_selection_state(&mut self) -> &mut PrimarySelectionState {
        &mut self.clipboard.primary
    }
}

impl WlrDataControlHandler for State {
    fn data_control_state(&mut self) -> &mut wlr_data_control::DataControlState {
        &mut self.clipboard.wlr
    }
}

impl ExtDataControlHandler for State {
    fn data_control_state(&mut self) -> &mut ext_data_control::DataControlState {
        &mut self.clipboard.ext
    }
}

// Idle notify (`ext-idle-notify`), so an idle daemon (swayidle) can act
// after a seat has been idle a while, and before sleep. Idle is per seat:
// input on one seat (an agent's) doesn't make another active.
//
// Idle inhibit (`zwp_idle_inhibit_manager_v1`): an app keeps idle off while
// it shows something to watch (mpv playing, a video call). An inhibitor
// counts while its surface's window is mapped and on a screen: on a
// workspace a connected screen shows, inside that screen, and the session
// isn't locked. It holds off idle for the seats on that workspace, the ones
// that see it (`State::seats_seeing`); a seat elsewhere (an agent at work on
// its own workspace) idles as before, and so does a seat whose workspace no
// screen shows.
//
// smithay's notifier has one inhibit flag for every seat, so wm doesn't use
// it. While an inhibitor exists, a timer checks every `INHIBIT_TICK` and
// counts as activity for the seats it holds: that restarts their idle
// timers, and an idle seat gets `resumed`, as with the flag. A seat no longer
// held gets activity once more, so its full timeout starts then. Timeouts
// shorter than the tick can still fire (swayidle's are whole seconds), and
// the tick restarts ext-idle-notify v2's input-idle timers too, which should
// ignore inhibitors.

const INHIBIT_TICK: std::time::Duration = std::time::Duration::from_millis(500);

/// Idle inhibit's global and its inhibitors.
pub struct Inhibitors {
    _global: IdleInhibitManagerState,
    /// One entry per inhibitor: a surface can have several.
    surfaces: Vec<WlSurface>,
    /// The seats held at the last check.
    held: Vec<usize>,
    /// Whether the check's timer runs.
    ticking: bool,
}

impl Inhibitors {
    pub fn new(dh: &DisplayHandle) -> Self {
        Self {
            _global: IdleInhibitManagerState::new::<State>(dh),
            surfaces: Vec::new(),
            held: Vec::new(),
            ticking: false,
        }
    }
}

impl State {
    /// `seat` had input: it isn't idle.
    pub fn seat_active(&mut self, seat: usize) {
        let handle = self.seats[seat].seat.clone();
        self.idle.notify_activity(&handle);
    }

    /// The seats that see what a screen shows of `ws`: the ones on it, while
    /// a connected screen shows it.
    pub fn seats_seeing(&self, ws: WorkspaceId) -> Vec<usize> {
        if !self.shown().any(|(_, w, _)| w == ws) {
            return Vec::new();
        }
        self.seats.list.iter().enumerate().filter(|(_, s)| s.workspace == ws).map(|(i, _)| i).collect()
    }

    /// The seats that an inhibitor on a screen holds awake.
    fn held_by_inhibitors(&self) -> Vec<usize> {
        let mut held = Vec::new();
        if self.is_locked() {
            return held;
        }
        for surface in &self.inhibitors.surfaces {
            let mut root = surface.clone();
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
            let Some(window) = self.window_for_surface(&root).filter(|_| is_mapped(&root)) else { continue };
            let on_screen = self.connected.iter().any(|id| {
                let screen = Rectangle::from_size(self.screen_size(*id));
                self.screens[id].space.element_geometry(&window).is_some_and(|g| g.overlaps(screen))
            });
            if let Some(ws) = self.workspace_of(&window).filter(|_| on_screen) {
                held.extend(self.seats_seeing(ws));
            }
        }
        held.sort_unstable();
        held.dedup();
        held
    }

    /// Activity for the seats inhibitors hold now and the ones they held
    /// before; whether any inhibitor is left.
    fn check_inhibitors(&mut self) -> bool {
        self.inhibitors.surfaces.retain(|s| s.is_alive());
        let held = self.held_by_inhibitors();
        let seats: Vec<usize> = self.inhibitors.held.iter().chain(&held).copied().collect();
        for seat in seats {
            self.seat_active(seat);
        }
        self.inhibitors.held = held;
        !self.inhibitors.surfaces.is_empty()
    }
}

impl IdleNotifierHandler for State {
    fn idle_notifier_state(&mut self) -> &mut IdleNotifierState<Self> {
        &mut self.idle
    }
}

impl IdleInhibitHandler for State {
    fn inhibit(&mut self, surface: WlSurface) {
        self.inhibitors.surfaces.push(surface);
        self.check_inhibitors();
        if self.inhibitors.ticking {
            return;
        }
        let timer = Timer::from_duration(INHIBIT_TICK);
        let inserted = self.loop_handle.insert_source(timer, |_, _, state| {
            if state.check_inhibitors() {
                return TimeoutAction::ToDuration(INHIBIT_TICK);
            }
            state.inhibitors.ticking = false;
            TimeoutAction::Drop
        });
        self.inhibitors.ticking = inserted.is_ok();
    }

    fn uninhibit(&mut self, surface: WlSurface) {
        if let Some(i) = self.inhibitors.surfaces.iter().position(|s| *s == surface) {
            self.inhibitors.surfaces.remove(i);
        }
        self.check_inhibitors();
    }
}
