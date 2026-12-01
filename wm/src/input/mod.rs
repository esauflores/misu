//! Input from the backend, delivered to the seat it belongs to, and the
//! actions bindings and the control socket run.

pub mod bindings;
pub mod cursor;
pub mod settings;

use smithay::reexports::wayland_server::{Resource as _, protocol::wl_surface::WlSurface};
use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, GestureBeginEvent as _, GestureEndEvent as _,
        GesturePinchUpdateEvent as _, GestureSwipeUpdateEvent as _, InputBackend, InputEvent, InputTime, KeyState,
        KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent,
    },
    input::{
        keyboard::{FilterResult, KeyboardSource, Keycode, Keysym, ModifiersState, keysyms},
        pointer::{self as gesture, AxisFrame, ButtonEvent, CursorImageStatus, MotionEvent},
    },
    utils::{Logical, Point, SERIAL_COUNTER, Size},
    wayland::shell::wlr_layer::{KeyboardInteractivity, Layer},
};

use crate::{
    Backend,
    layout::Direction,
    state::{LAUNCH_ENV, ScreenId, State},
};

/// linux/input-event-codes.h
pub const BTN_LEFT: u32 = 0x110;
pub const BTN_RIGHT: u32 = 0x111;
pub const BTN_MIDDLE: u32 = 0x112;

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Spawn(String),
    Close,
    Focus(Direction),
    /// The first (false) or last (true) column.
    FocusEnd(bool),
    /// The window the seat focused before this one.
    FocusPrevious,
    Move(Direction),
    Workspace(usize),
    AiWorkspace,
    /// And, with `true`, go there with it.
    MoveToWorkspace(usize, bool),
    /// On, off, or toggle (None), for the seat.
    Animations(Option<bool>),
    /// The focused window full screen: on, off, or toggle (None).
    Fullscreen(Option<bool>),
    /// Nested only: send the host's input to the next seat.
    NextSeat,
    /// Read the config file again (bindings, modifier, devices).
    Reload,
    Quit,
    /// Quit with `RESTART_EXIT`, for the session to start wm again.
    Restart,
}

/// Keep physical-device motion inside its seat's screen, including tiny modes.
pub fn clamp_pointer(pos: Point<f64, Logical>, size: Size<i32, Logical>) -> Point<f64, Logical> {
    (pos.x.clamp(0.0, (size.w - 1).max(0) as f64), pos.y.clamp(0.0, (size.h - 1).max(0) as f64)).into()
}

/// VT switching belongs to the direct session; nested shortcuts go to clients.
pub fn virtual_terminal(backend: Backend, mods: &ModifiersState, sym: Keysym) -> Option<i32> {
    (backend == Backend::Drm && mods.ctrl && mods.alt && (keysyms::KEY_F1..=keysyms::KEY_F12).contains(&sym.raw()))
        .then(|| (sym.raw() - keysyms::KEY_F1 + 1) as i32)
}

enum KeyboardAction {
    Run(Vec<Action>),
    ChangeVt(i32),
    Suppress,
}

impl State {
    /// Input from a device assigned to a particular user seat.
    pub fn process_seat_input_event<I: InputBackend>(&mut self, event: InputEvent<I>, seat: usize, screen: ScreenId) {
        match event {
            InputEvent::Keyboard { event, .. } => {
                self.keyboard_input(seat, KeyboardSource::MAIN, event.key_code(), event.state(), Event::time(&event));
            }
            InputEvent::PointerMotionAbsolute { event, .. } => {
                let size = self.screen_size(screen);
                let pos = clamp_pointer(event.position_transformed(size), size);
                self.pointer_moved(seat, pos, Event::time(&event));
            }
            InputEvent::PointerMotion { event, .. } => {
                let pointer = self.seats[seat].seat.get_pointer().unwrap();
                let pos = clamp_pointer(pointer.current_location() + event.delta(), self.screen_size(screen));
                self.pointer_moved(seat, pos, Event::time(&event));
            }
            InputEvent::PointerButton { event, .. } => {
                self.pointer_button(seat, event.button_code(), event.state(), Event::time(&event));
            }
            InputEvent::PointerAxis { event, .. } => {
                self.seat_active(seat);
                let mut frame = AxisFrame::new(Event::time(&event)).source(event.source());
                for axis in [Axis::Horizontal, Axis::Vertical] {
                    let discrete = event.amount_v120(axis);
                    let amount = event.amount(axis).unwrap_or_else(|| discrete.unwrap_or(0.0) * 15.0 / 120.0);
                    if amount != 0.0 {
                        frame = frame.value(axis, amount);
                        if let Some(discrete) = discrete {
                            frame = frame.v120(axis, discrete as i32);
                        }
                    } else if event.source() == AxisSource::Finger && event.amount(axis) == Some(0.0) {
                        frame = frame.stop(axis);
                    }
                }
                self.pointer_axis(seat, frame, Event::time(&event));
            }
            event => self.gesture(seat, event),
        }
    }

    /// A touchpad gesture, for the app under the pointer: pinch to zoom, and
    /// fingers resting on the pad stop Chromium's scroll fling.
    fn gesture<I: InputBackend>(&mut self, seat: usize, event: InputEvent<I>) {
        self.seat_active(seat);
        // A gesture starts where `seat`'s pointer is (see `repoint`).
        if matches!(
            event,
            InputEvent::GestureSwipeBegin { .. }
                | InputEvent::GesturePinchBegin { .. }
                | InputEvent::GestureHoldBegin { .. }
        ) {
            self.repoint(seat, InputTime::now());
        }
        let pointer = self.delivering_pointer(seat);
        let serial = SERIAL_COUNTER.next_serial();
        match event {
            InputEvent::GestureSwipeBegin { event } => {
                pointer.gesture_swipe_begin(
                    self,
                    &gesture::GestureSwipeBeginEvent { serial, time: Event::time(&event), fingers: event.fingers() },
                );
            }
            InputEvent::GestureSwipeUpdate { event } => {
                pointer.gesture_swipe_update(
                    self,
                    &gesture::GestureSwipeUpdateEvent { time: Event::time(&event), delta: event.delta() },
                );
            }
            InputEvent::GestureSwipeEnd { event } => {
                pointer.gesture_swipe_end(
                    self,
                    &gesture::GestureSwipeEndEvent { serial, time: Event::time(&event), cancelled: event.cancelled() },
                );
            }
            InputEvent::GesturePinchBegin { event } => {
                pointer.gesture_pinch_begin(
                    self,
                    &gesture::GesturePinchBeginEvent { serial, time: Event::time(&event), fingers: event.fingers() },
                );
            }
            InputEvent::GesturePinchUpdate { event } => {
                let (time, delta, scale, rotation) =
                    (Event::time(&event), event.delta(), event.scale(), event.rotation());
                pointer.gesture_pinch_update(self, &gesture::GesturePinchUpdateEvent { time, delta, scale, rotation });
            }
            InputEvent::GesturePinchEnd { event } => {
                pointer.gesture_pinch_end(
                    self,
                    &gesture::GesturePinchEndEvent { serial, time: Event::time(&event), cancelled: event.cancelled() },
                );
            }
            InputEvent::GestureHoldBegin { event } => {
                pointer.gesture_hold_begin(
                    self,
                    &gesture::GestureHoldBeginEvent { serial, time: Event::time(&event), fingers: event.fingers() },
                );
            }
            InputEvent::GestureHoldEnd { event } => {
                pointer.gesture_hold_end(
                    self,
                    &gesture::GestureHoldEndEvent { serial, time: Event::time(&event), cancelled: event.cancelled() },
                );
            }
            _ => {}
        }
    }

    /// Scroll `seat`'s pointer by `frame`. The pointer is pointed again only
    /// if what is under it moved or changed (the view scrolled under it): a
    /// motion frame before every scroll made Chromium time each scroll as
    /// instant, so lifting the fingers flung far; one shared frame lost GTK's
    /// scroll (the e2e run's notches).
    pub(crate) fn pointer_axis(&mut self, seat: usize, frame: AxisFrame, time: InputTime) {
        self.repoint(seat, time);
        let pointer = self.delivering_pointer(seat);
        pointer.axis(self, frame);
        pointer.frame(self);
    }

    /// Point `seat`'s pointer again, before a scroll or gesture, if what is
    /// under it moved or changed (the view scrolled under it), or its
    /// carrier's pointer was moved by the carrier itself (to its own place,
    /// or another surface in its own view).
    fn repoint(&mut self, seat: usize, time: InputTime) {
        let pointer = self.seats[seat].seat.get_pointer().unwrap();
        let moved = self.seats[seat].carrier.is_some_and(|(c, _)| {
            let theirs = self.seats[c].seat.get_pointer().unwrap();
            theirs.current_location() != pointer.current_location()
                || theirs.current_focus() != self.seats[seat].pointer_under.as_ref().map(|(s, _)| s.clone())
        });
        if !pointer.is_grabbed()
            && (moved || self.surface_under(seat, pointer.current_location()) != self.seats[seat].pointer_under)
        {
            self.pointer_motion(seat, pointer.current_location(), time);
        }
    }

    /// Returns a requested VT switch for the DRM backend to execute.
    pub fn keyboard_input(
        &mut self,
        seat: usize,
        source: KeyboardSource,
        keycode: Keycode,
        key_state: KeyState,
        time: InputTime,
    ) -> Option<i32> {
        self.seat_active(seat);
        if key_state == KeyState::Pressed {
            let to = self.seats[seat]
                .seat
                .get_keyboard()
                .and_then(|k| k.current_focus())
                .and_then(|f| f.client())
                .map(|c| c.id());
            self.seats.list[seat].pressed = Some((std::time::Instant::now(), to));
        }
        let backend = self.config.backend;
        let keyboard = self.seats[seat].seat.get_keyboard().unwrap();
        let intercepted = keyboard.input_intercept(
            source,
            self,
            keycode,
            key_state,
            |state, mods, handle| {
                // Remember intercepted presses so releases stay intercepted even
                // when Ctrl/Alt was released before the function key.
                if key_state == KeyState::Released && state.seats[seat].intercepted_keys.remove(&keycode) {
                    return FilterResult::Intercept(KeyboardAction::Suppress);
                }
                // Shift+digits give symbols, so match on the unshifted key.
                let sym = handle.raw_latin_sym_or_raw_current_sym().unwrap_or(handle.modified_sym());
                if key_state == KeyState::Pressed {
                    if let Some(vt) = virtual_terminal(backend, mods, sym) {
                        state.seats[seat].intercepted_keys.insert(keycode);
                        return FilterResult::Intercept(KeyboardAction::ChangeVt(vt));
                    }
                    let allowed = !state.is_locked()
                        || state.config.locked_bindings.contains(&crate::input::bindings::pressed(mods, sym));
                    if allowed && let Some(actions) = state.config.bindings.get(mods, sym) {
                        let actions = actions.to_vec();
                        state.seats[seat].intercepted_keys.insert(keycode);
                        return FilterResult::Intercept(KeyboardAction::Run(actions));
                    }
                }
                FilterResult::Forward
            },
        );
        let action = match intercepted? {
            (FilterResult::Intercept(action), _) => Some(action),
            (FilterResult::Forward, mods_changed) => {
                self.forward_key(seat, keycode, key_state, time, mods_changed);
                None
            }
        };
        match action {
            Some(KeyboardAction::Run(actions)) => {
                for action in actions {
                    self.run(seat, action);
                }
            }
            Some(KeyboardAction::ChangeVt(vt)) => return Some(vt),
            _ => {}
        }
        None
    }

    /// A key `seat` didn't take for a binding, to the app it focuses: through
    /// its keyboard, and a carrier's too (see `carrier`), on a source of its
    /// own so the carrier's own keys stay apart. A release also goes where
    /// its press went.
    fn forward_key(&mut self, seat: usize, keycode: Keycode, key_state: KeyState, time: InputTime, mods_changed: bool) {
        let keyboard = self.seats[seat].seat.get_keyboard().unwrap();
        let serial = SERIAL_COUNTER.next_serial();
        let carrier = match key_state {
            KeyState::Released => self.seats.list[seat].carried_keys.remove(&keycode),
            KeyState::Pressed => {
                let focus = keyboard.current_focus();
                let carrier = focus.as_ref().and_then(|f| self.carrier(seat, f, true));
                if let Some(c) = carrier {
                    let theirs = self.seats[c].seat.get_keyboard().unwrap();
                    if theirs.current_focus() != focus {
                        theirs.set_focus(self, focus, serial);
                    }
                    self.seats.list[seat].carried_keys.insert(keycode, c);
                }
                carrier
            }
        };
        // Its own keyboard's focus gets every key too, carried or not (an
        // app that didn't take its seat gets nothing from it): a window it
        // came to holding a carried key (Super, after Super+1 left the
        // carried app) was told the key is down, and would keep it down.
        keyboard.input_forward(self, keycode, key_state, serial, time, mods_changed);
        let Some(c) = carrier else { return };
        let source = self.seats[seat].carried_source;
        let theirs = self.seats[c].seat.get_keyboard().unwrap();
        theirs.input_from_source(source, self, keycode, key_state, serial, time, |_, _, _| FilterResult::<()>::Forward);
        // Once its keys there are up, the carrier's keyboard goes back to
        // what the carrier focuses: its own next keys don't land in the app
        // `seat` typed in. Not while a menu holds it.
        if key_state == KeyState::Released
            && !self.seats[seat].carried_keys.values().any(|&k| k == c)
            && !theirs.is_grabbed()
        {
            self.update_keyboard(c);
        }
    }

    /// The seat's pointer moved there (a device, or `wm msg pointer`): with
    /// focus following the mouse, the window it is now on takes the seat's
    /// keyboard, without scrolling. Not while a menu or a layer surface
    /// (fuzzel) holds it.
    pub fn pointer_moved(&mut self, seat: usize, pos: Point<f64, Logical>, time: InputTime) {
        self.seat_active(seat);
        self.seats.list[seat].pointer_used = true;
        self.pointer_motion(seat, pos, time);
        let data = &self.seats[seat];
        if !self.config.input.focus_follows_mouse
            || data.layer_focus.is_some()
            || data.seat.get_pointer().unwrap().is_grabbed()
            || data.seat.get_keyboard().unwrap().is_grabbed()
            || self.delivering_pointer(seat).is_grabbed()
        {
            return;
        }
        if let Some((window, _)) = self.window_under(seat, pos)
            && data.focus.as_ref() != Some(&window)
        {
            self.focus(seat, Some(window), false);
        }
    }

    pub fn pointer_motion(&mut self, seat: usize, pos: Point<f64, Logical>, time: InputTime) {
        let under = self.surface_under(seat, pos);
        self.seats.list[seat].on_x11_edge = under.as_ref().is_some_and(|(s, _)| self.on_x11_edge(seat, s, pos));
        self.seats.list[seat].pointer_under = under.clone();
        // Over nothing (the background), the default cursor: no app sets it.
        if under.is_none() {
            self.seats.list[seat].cursor = CursorImageStatus::default_named();
        }
        // A button it pressed through its carrier (a drag) keeps it carried;
        // one it pressed with its own pointer (a drag out of its own app)
        // keeps it its own, so each release goes where its press went.
        let data = &self.seats[seat];
        let carrier = if !data.carried_buttons.is_empty() {
            data.carrier.map(|(c, _)| c)
        } else if data.seat.get_pointer().unwrap().is_grabbed() {
            None
        } else {
            under.as_ref().and_then(|(s, _)| self.carrier(seat, s, false))
        };
        self.carry_pointer(seat, carrier, time);
        let pointer = self.seats[seat].seat.get_pointer().unwrap();
        let own = if carrier.is_some() { None } else { under.clone() };
        pointer.motion(self, own, &MotionEvent { location: pos, serial: SERIAL_COUNTER.next_serial(), time });
        pointer.frame(self);
        match carrier {
            Some(c) => {
                let pointer = self.seats[c].seat.get_pointer().unwrap();
                pointer.motion(self, under, &MotionEvent { location: pos, serial: SERIAL_COUNTER.next_serial(), time });
                pointer.frame(self);
            }
            // Its own move: where a borrower gives it back.
            None => {
                for data in &mut self.seats.list {
                    if let Some((c, home)) = &mut data.carrier
                        && *c == seat
                    {
                        *home = pos;
                    }
                }
            }
        }
    }

    /// The seat whose pointer or keyboard (`keyboard`) takes `seat`'s input
    /// to `surface`'s app instead of its own: one the app took when it took
    /// one seat only and not `seat`'s. An app an agent launched sees its
    /// seat and the user's, and Zed takes the last, so the user's input
    /// goes through the agent's seat; Chromium takes the first. Only the
    /// user's seat (0) borrows: an agent's input moving the user's pointer
    /// would take it from under the user.
    fn carrier(&self, seat: usize, surface: &WlSurface, keyboard: bool) -> Option<usize> {
        if seat != 0 {
            return None;
        }
        let client = surface.client()?;
        let took = |i: usize| {
            let seat = &self.seats[i].seat;
            if keyboard {
                seat.get_keyboard().unwrap().client_keyboards(&client).next().is_some()
            } else {
                seat.get_pointer().unwrap().client_pointers(&client).next().is_some()
            }
        };
        if took(seat) {
            return None;
        }
        (0..self.seats.list.len()).find(|&i| i != seat && took(i))
    }

    /// `seat`'s pointer carried by `carrier` from now on: a previous one
    /// goes back to where its own pointer was.
    fn carry_pointer(&mut self, seat: usize, carrier: Option<usize>, time: InputTime) {
        if self.seats[seat].carrier.map(|(c, _)| c) == carrier {
            return;
        }
        if let Some((c, home)) = self.seats.list[seat].carrier.take() {
            self.seats.list[seat].carried_buttons.clear();
            self.pointer_motion(c, home, time);
        }
        if let Some(c) = carrier {
            let home = self.seats[c].seat.get_pointer().unwrap().current_location();
            self.seats.list[seat].carrier = Some((c, home));
        }
    }

    /// The pointer `seat`'s buttons, wheel and gestures go through: its
    /// carrier's, while it has one.
    fn delivering_pointer(&self, seat: usize) -> smithay::input::pointer::PointerHandle<State> {
        let seat = self.seats[seat].carrier.map_or(seat, |(c, _)| c);
        self.seats[seat].seat.get_pointer().unwrap()
    }

    /// Point `seat`'s pointer at what is under it now: the view may have
    /// scrolled, or the seat changed workspace, since it last moved.
    pub fn refresh_pointer(&mut self, seat: usize, time: InputTime) {
        let pointer = self.seats[seat].seat.get_pointer().unwrap();
        if !pointer.is_grabbed() {
            self.pointer_motion(seat, pointer.current_location(), time);
        }
    }

    pub fn pointer_button(&mut self, seat: usize, button: u32, state: ButtonState, time: InputTime) {
        self.seat_active(seat);
        self.seats.list[seat].pointer_used = true;
        if state == ButtonState::Pressed {
            let to = self.seats[seat].pointer_under.as_ref().and_then(|(s, _)| s.client()).map(|c| c.id());
            self.seats.list[seat].pressed = Some((std::time::Instant::now(), to));
            // A hand on a layer surface (a bar): its process may pause a seat.
            // A press through the socket takes any back, so it can't borrow
            // the user's click.
            self.seats.list[seat].hand = None;
            if !self.remote_input {
                let layer = self.seats[seat].pointer_under.as_ref().and_then(|(s, _)| {
                    let mut root = s.clone();
                    while let Some(parent) = smithay::wayland::compositor::get_parent(&root) {
                        root = parent;
                    }
                    self.layer_of(&root).and_then(|_| root.client())
                });
                self.seats.list[seat].hand = layer.map(|c| (std::time::Instant::now(), c.id()));
            }
            self.refresh_pointer(seat, time);
        }
        let pointer = self.delivering_pointer(seat);
        let serial = SERIAL_COUNTER.next_serial();
        if state == ButtonState::Pressed && !pointer.is_grabbed() {
            self.click_focus(seat, self.seats[seat].seat.get_pointer().unwrap().current_location());
        }
        if self.seats[seat].carrier.is_some() {
            let buttons = &mut self.seats.list[seat].carried_buttons;
            match state {
                ButtonState::Pressed => buttons.insert(button),
                ButtonState::Released => buttons.remove(&button),
            };
        }
        pointer.button(self, &ButtonEvent { button, state, serial, time });
        pointer.frame(self);
    }

    /// A click focuses what it lands on, without scrolling: a window is
    /// visible already. A layer surface takes the keyboard if it wants it; a
    /// click on a window takes it back, unless a layer surface holds it
    /// (`Exclusive`, fuzzel).
    fn click_focus(&mut self, seat: usize, pos: Point<f64, Logical>) {
        let layer = |state: &Self, layers: &[Layer]| state.layer_under(seat, layers, pos).map(|(l, _, _)| l);
        let mut target = layer(self, &[Layer::Overlay, Layer::Top]);
        if target.is_none() {
            if let Some((window, _)) = self.window_under(seat, pos) {
                let held = self.seats[seat]
                    .layer_focus
                    .as_ref()
                    .is_some_and(|l| l.cached_state().keyboard_interactivity == KeyboardInteractivity::Exclusive);
                if !held {
                    self.seats[seat].layer_focus = None;
                }
                return self.focus(seat, Some(window), false);
            }
            target = layer(self, &[Layer::Bottom, Layer::Background]);
        }
        if let Some(layer) = target.filter(|l| l.can_receive_keyboard_focus()) {
            self.focus_layer(seat, Some(layer));
        }
    }

    pub fn run(&mut self, seat: usize, action: Action) {
        match action {
            Action::Spawn(command) => {
                // Its windows open on this seat's workspace (see `home_seat`).
                let spawned = crate::state::own_session(&mut std::process::Command::new("sh"))
                    .arg("-c")
                    .arg(&command)
                    .env(LAUNCH_ENV, seat.to_string())
                    .env("XDG_ACTIVATION_TOKEN", self.spawn_token(seat))
                    .spawn();
                match spawned {
                    // Reaped when it exits, so it leaves no zombie.
                    Ok(mut child) => {
                        self.note_spawn(child.id(), seat);
                        drop(std::thread::spawn(move || child.wait()));
                    }
                    Err(err) => tracing::warn!("couldn't run {command}: {err}"),
                }
            }
            Action::Close => {
                if let Some(t) = self.seats[seat].focus.as_ref().and_then(|w| w.toplevel()) {
                    t.send_close();
                }
            }
            Action::Focus(dir) => self.focus_dir(seat, dir),
            Action::FocusEnd(last) => self.focus_end(seat, last),
            Action::FocusPrevious => self.focus_previous(seat),
            Action::Move(dir) => self.move_dir(seat, dir),
            Action::Workspace(index) => self.switch_workspace(seat, index),
            Action::AiWorkspace => {
                if let Err(err) = self.show_ai_workspace(seat) {
                    tracing::warn!("could not show workspace 0: {err}");
                }
            }
            Action::MoveToWorkspace(index, follow) => self.move_to_workspace(seat, index, follow),
            Action::Animations(on) => self.set_animations(seat, on),
            Action::Fullscreen(on) => {
                if let Some(window) = self.seats[seat].focus.clone() {
                    self.set_fullscreen(&window, on, Some(seat));
                }
            }
            Action::NextSeat => {
                self.seats.active = (self.seats.active + 1) % self.seats.list.len();
                self.show_active_seat();
                tracing::info!("host input now drives seat{}", self.seats.active);
            }
            Action::Reload => self.reload(),
            Action::Quit => self.loop_signal.stop(),
            Action::Restart => {
                self.restart = true;
                tracing::info!("restarting");
                self.loop_signal.stop();
            }
        }
    }
}
