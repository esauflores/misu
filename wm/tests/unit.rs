//! Unit tests, a module per subject: `cargo test --test unit layout::` runs one.

/// The config `source` with these flags (and no other file).
fn load(source: &str, flags: wm::Flags) -> Result<wm::Config, String> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("wm-config-{}-{n}.json", std::process::id()));
    std::fs::write(&path, source).unwrap();
    let config = wm::Config::load(wm::Flags { config: Some(path.clone()), ..flags });
    std::fs::remove_file(&path).unwrap();
    config
}

mod layout {
    use std::{
        cell::Cell,
        rc::Rc,
        time::{Duration, Instant},
    };

    use smithay::utils::{Logical, Point, Rectangle, Size};
    use wm::layout::{
        DEFAULT_WIDTH, DURATION, Direction, GAP, Tile, Workspace, dialog_size, extension_window, fit_in, fixed_dialog,
    };

    /// A window that remembers the size it was asked to take.
    #[derive(Debug, Clone)]
    struct Fake {
        id: u32,
        size: Rc<Cell<Option<(i32, i32)>>>,
        fullscreen: Rc<Cell<bool>>,
    }

    impl PartialEq for Fake {
        fn eq(&self, other: &Self) -> bool {
            self.id == other.id
        }
    }

    impl Tile for Fake {
        fn configure(&self, size: Size<i32, Logical>, fullscreen: bool) {
            self.size.set(Some((size.w, size.h)));
            self.fullscreen.set(fullscreen);
        }

        /// What it was told, else a dialog's 300×200.
        fn size(&self) -> Size<i32, Logical> {
            self.size.get().unwrap_or(DIALOG).into()
        }
    }

    const DIALOG: (i32, i32) = (300, 200);

    fn fake(id: u32) -> Fake {
        Fake { id, size: Rc::default(), fullscreen: Rc::default() }
    }

    const OUT: (i32, i32) = (1000, 600);
    const ME: usize = 0;
    const OTHER: usize = 1;

    fn out() -> Size<i32, Logical> {
        OUT.into()
    }

    /// A default column's width on a screen `w` wide.
    fn width_on(w: i32) -> i32 {
        (w as f64 * DEFAULT_WIDTH - GAP as f64 * (1.0 + DEFAULT_WIDTH)) as i32
    }

    fn column_width() -> i32 {
        width_on(OUT.0)
    }

    /// Workspace with windows 1..=n, added in order, animated.
    fn workspace(n: u32, now: Instant) -> (Workspace<Fake>, Vec<Fake>) {
        let mut ws = Workspace::new(out());
        let windows: Vec<Fake> = (1..=n).map(fake).collect();
        for w in &windows {
            ws.add(w.clone(), None, now, true);
        }
        (ws, windows)
    }

    fn xs(ws: &Workspace<Fake>) -> Vec<(u32, i32)> {
        ws.targets().map(|(w, r)| (w.id, r.loc.x)).collect()
    }

    fn screen_xs(ws: &Workspace<Fake>, seat: usize, now: Instant) -> Vec<i32> {
        ws.positions(seat, now).map(|(_, p)| p.x).collect()
    }

    /// Third window's right edge, gap included, minus the screen: the view that
    /// just shows it.
    fn view_showing_third() -> f64 {
        let w = column_width();
        (3 * GAP + 2 * w + w + GAP - OUT.0) as f64
    }

    #[test]
    fn columns_fill_from_the_left_with_gaps() {
        let now = Instant::now();
        let (ws, windows) = workspace(3, now);
        let w = column_width();
        assert_eq!(xs(&ws), vec![(1, GAP), (2, 2 * GAP + w), (3, 3 * GAP + 2 * w)]);
        // One column and its gaps fill the screen exactly: an app per screen.
        assert_eq!(2 * GAP + w, OUT.0);
        for window in &windows {
            assert_eq!(window.size.get(), Some((w, OUT.1 - 2 * GAP)));
        }
        let rect = ws.targets().next().unwrap().1;
        assert_eq!((rect.loc.y, rect.size.h), (GAP, OUT.1 - 2 * GAP));
    }

    #[test]
    fn adds_after_a_given_window() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(2, now);
        ws.add(fake(9), Some(&windows[0]), now, true);
        let order: Vec<u32> = ws.windows().map(|w| w.id).collect();
        assert_eq!(order, vec![1, 9, 2]);
    }

    #[test]
    fn reveal_scrolls_only_as_far_as_needed() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(3, now);
        assert_eq!(ws.view_target(ME), 0.0);
        ws.reveal(ME, &windows[0], now, true);
        assert_eq!(ws.view_target(ME), 0.0, "visible already: nothing moves");
        ws.reveal(ME, &windows[1], now, true);
        assert_eq!(ws.view_target(ME), (GAP + column_width()) as f64, "one column over");
        ws.reveal(ME, &windows[2], now, true);
        assert_eq!(ws.view_target(ME), view_showing_third());
        ws.reveal(ME, &windows[0], now, true);
        assert_eq!(ws.view_target(ME), 0.0, "back to the first's left edge, gap included");
    }

    #[test]
    fn each_seat_has_its_own_view() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(3, now);
        ws.reveal(OTHER, &windows[2], now, false);
        assert_eq!(ws.view_target(OTHER), view_showing_third());
        assert_eq!(ws.view_target(ME), 0.0, "the other seat scrolling doesn't scroll mine");
        let later = now + DURATION * 2;
        assert_eq!(screen_xs(&ws, ME, later)[0], GAP);
        assert!(screen_xs(&ws, OTHER, later)[0] < 0, "the other seat sees the first one scrolled off");
    }

    #[test]
    fn removing_hands_focus_to_a_neighbor_and_closes_the_gap() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(3, now);
        assert_eq!(ws.remove(&windows[1], now, true).map(|w| w.id), Some(3));
        assert_eq!(xs(&ws), vec![(1, GAP), (3, 2 * GAP + column_width())]);
        assert_eq!(ws.remove(&windows[2], now, true).map(|w| w.id), Some(1));
        assert_eq!(ws.remove(&windows[0], now, true), None);
        assert!(ws.is_empty());
    }

    #[test]
    fn removing_pulls_every_view_back() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(3, now);
        ws.reveal(ME, &windows[2], now, true);
        ws.reveal(OTHER, &windows[2], now, true);
        ws.remove(&windows[2], now, true);
        let last = (GAP + column_width()) as f64;
        assert_eq!(ws.view_target(ME), last, "back to the one now last, not past it");
        assert_eq!(ws.view_target(OTHER), last);
    }

    #[test]
    fn a_seat_no_screen_shows_sees_where_things_end_up() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(3, now);
        ws.finish();
        // its view on the first column, which closes: the second slides in
        ws.remove(&windows[0], now, true);
        let soon = now + Duration::from_millis(50);
        let live: Vec<i32> = ws.rects(OTHER, soon).map(|(_, r)| r.loc.x).collect();
        let settled: Vec<i32> = ws.settled_rects(OTHER).map(|(_, r)| r.loc.x).collect();
        let view = ws.view_target(OTHER);
        let end: Vec<i32> = ws.targets().map(|(_, r)| r.loc.x - view as i32).collect();
        assert_ne!(live, end, "the live columns are still sliding");
        assert_eq!(settled, end, "the settled ones are already where they end up");
    }

    #[test]
    fn neighbors_and_moves() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(3, now);
        assert_eq!(ws.neighbor(&windows[0], Direction::Left), None);
        assert_eq!(ws.neighbor(&windows[0], Direction::Right).map(|w| w.id), Some(2));
        assert_eq!(ws.neighbor(&windows[2], Direction::Right), None);
        ws.move_column(&windows[0], Direction::Right, now, true);
        assert_eq!(ws.windows().map(|w| w.id).collect::<Vec<_>>(), vec![2, 1, 3]);
        ws.move_column(&windows[2], Direction::Right, now, true);
        assert_eq!(ws.windows().map(|w| w.id).collect::<Vec<_>>(), vec![2, 1, 3], "already last");
    }

    #[test]
    fn animates_then_settles() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(3, now);
        ws.reveal(ME, &windows[2], now, true);
        assert!(ws.is_animating(ME, now));
        assert_eq!(screen_xs(&ws, ME, now)[0], GAP, "the view starts where it was");
        let later = now + DURATION + Duration::from_millis(1);
        assert!(!ws.is_animating(ME, later));
        let target: Vec<i32> = ws.targets().map(|(_, r)| r.loc.x - view_showing_third() as i32).collect();
        assert_eq!(screen_xs(&ws, ME, later), target);
    }

    #[test]
    fn a_seat_without_animations_jumps_while_another_animates() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(3, now);
        let settled = now + DURATION * 2;
        ws.reveal(ME, &windows[2], settled, true);
        ws.reveal(OTHER, &windows[2], settled, false);
        assert!(ws.is_animating(ME, settled));
        assert!(!ws.is_animating(OTHER, settled), "the other seat is there already");
        assert_eq!(ws.view(OTHER, settled), view_showing_third());
    }

    #[test]
    fn unanimated_changes_jump() {
        let now = Instant::now();
        let mut ws = Workspace::new(out());
        let windows: Vec<Fake> = (1..=3).map(fake).collect();
        for w in &windows {
            ws.add(w.clone(), None, now, false);
        }
        ws.move_column(&windows[0], Direction::Right, now, false);
        assert!(!ws.is_animating(ME, now));
        let target: Vec<i32> = ws.targets().map(|(_, r)| r.loc.x).collect();
        assert_eq!(screen_xs(&ws, ME, now), target);
    }

    #[test]
    fn finish_stops_everything_where_it_was_headed() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(3, now);
        ws.reveal(ME, &windows[2], now, true);
        ws.move_column(&windows[0], Direction::Right, now, true);
        ws.finish();
        assert!(!ws.is_animating(ME, now));
        assert_eq!(ws.view(ME, now), view_showing_third());
    }

    #[test]
    fn new_window_appears_in_place_while_others_slide() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(2, now);
        let settled = now + DURATION * 2;
        ws.add(fake(9), Some(&windows[0]), settled, true);
        let pos: Vec<(u32, i32)> = ws.positions(ME, settled).map(|(w, p)| (w.id, p.x)).collect();
        let w = column_width();
        assert_eq!(pos[1], (9, 2 * GAP + w), "the new one starts where it belongs");
        assert_eq!(pos[2], (2, 2 * GAP + w), "the one it displaced starts where it was");
        assert!(ws.is_animating(ME, settled));
    }

    #[test]
    fn resizing_relays_columns() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(3, now);
        ws.reveal(ME, &windows[2], now, false);
        let wide: Size<i32, Logical> = (3000, 600).into();
        ws.set_area(Rectangle::from_size(wide), wide, now, false);
        assert_eq!(ws.size(), wide);
        let w = width_on(3000);
        assert_eq!(windows[0].size.get(), Some((w, 600 - 2 * GAP)));
        // Three half-width columns still don't fit, and the view is in range: kept.
        assert_eq!(ws.view_target(ME), view_showing_third());
        // Narrower than before, the last column ends further left: pulled back to it.
        ws.set_area(Rectangle::from_size((600, 600).into()), (600, 600).into(), now, false);
        let w = width_on(600);
        let end = (GAP + 3 * (w + GAP) - 600) as f64;
        assert!(end < view_showing_third());
        assert_eq!(ws.view_target(ME), end);
    }

    #[test]
    fn a_dialog_floats_over_its_parent() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(2, now);
        let dialog = fake(9);
        ws.add_float(dialog.clone(), Some(&windows[1]));
        assert!(ws.is_floating(&dialog) && ws.contains(&dialog));
        assert_eq!(dialog.size.get(), None, "it keeps its own size");
        assert_eq!(ws.windows().count(), 3);
        // Centered over its parent, as each seat sees it: off my screen at
        // first, on the other's once it scrolls there.
        let center = |ws: &Workspace<Fake>, seat| {
            let pos: Vec<_> = ws.positions(seat, now).map(|(w, p)| (w.id, p)).collect();
            let parent = pos.iter().find(|(id, _)| *id == 2).unwrap().1;
            let float = pos.last().unwrap();
            assert_eq!(float.0, 9, "drawn last, over the columns");
            (float.1.x - parent.x, float.1.y - parent.y)
        };
        let over = ((column_width() - DIALOG.0) / 2, (OUT.1 - 2 * GAP - DIALOG.1) / 2);
        assert_eq!(center(&ws, ME), over);
        ws.reveal(OTHER, &dialog, now, false);
        assert_eq!(ws.view_target(OTHER), (GAP + column_width()) as f64, "revealing it shows its parent's column");
        assert_eq!(center(&ws, OTHER), over);
        // Beside it are its parent's neighbors; closing it hands focus back.
        assert_eq!(ws.neighbor(&dialog, Direction::Left).map(|w| w.id), Some(1));
        assert_eq!(ws.remove(&dialog, now, false).map(|w| w.id), Some(2));
        assert!(!ws.contains(&dialog));
    }

    #[test]
    fn a_dialog_whose_parent_closes_centers_on_the_screen() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(1, now);
        let dialog = fake(9);
        ws.add_float(dialog.clone(), Some(&windows[0]));
        ws.remove(&windows[0], now, false);
        let (_, rect) = ws.targets().find(|(w, _)| w.id == 9).unwrap();
        assert_eq!((rect.loc.x, rect.loc.y), ((OUT.0 - DIALOG.0) / 2, (OUT.1 - DIALOG.1) / 2));
        // A parent from elsewhere counts as none.
        ws.add_float(fake(10), Some(&fake(77)));
        assert!(ws.targets().any(|(w, r)| w.id == 10 && r.loc.x == (OUT.0 - DIALOG.0) / 2));
    }

    #[test]
    fn a_bar_takes_room_from_the_area() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(2, now);
        // A 30 px bar along the top: the columns start under it and are
        // that much shorter; along the screen nothing changes.
        ws.set_area(Rectangle::new((0, 30).into(), (OUT.0, OUT.1 - 30).into()), out(), now, false);
        assert_eq!(windows[0].size.get(), Some((column_width(), OUT.1 - 30 - 2 * GAP)));
        let pos: Vec<_> = ws.positions(ME, now).map(|(w, p)| (w.id, (p.x, p.y))).collect();
        assert_eq!(pos, vec![(1, (GAP, 30 + GAP)), (2, (2 * GAP + column_width(), 30 + GAP))]);
        assert_eq!(ws.targets().next().unwrap().1.loc.y, 30 + GAP);
        // One along the left edge shifts them right.
        ws.set_area(Rectangle::new((40, 0).into(), (OUT.0 - 40, OUT.1).into()), out(), now, false);
        assert_eq!(ws.positions(ME, now).next().unwrap().1, (40 + GAP, GAP).into());
    }

    #[test]
    fn full_screen_covers_the_whole_screen_bar_and_all() {
        let now = Instant::now();
        let (mut ws, windows) = workspace(3, now);
        // A 40 px bar on the left.
        ws.set_area(Rectangle::new((40, 0).into(), (OUT.0 - 40, OUT.1).into()), out(), now, false);
        assert!(ws.set_fullscreen(&windows[1], None, now, false));
        assert!(ws.is_fullscreen(&windows[1]));
        assert_eq!((windows[1].size.get(), windows[1].fullscreen.get()), (Some(OUT), true));
        ws.reveal(ME, &windows[1], now, false);
        let rects: Vec<_> = ws.positions(ME, now).map(|(w, p)| (w.id, p.x)).collect();
        assert_eq!(rects[1], (2, 0), "at the screen's corner, over the bar");
        assert_eq!(ws.positions(ME, now).nth(1).unwrap().1.y, 0);
        assert!(rects[0].1 + width_on(OUT.0 - 40) <= 40, "the one before is under the bar, out of sight: {rects:?}");
        assert!(rects[2].1 >= OUT.0, "the one after starts past the screen: {rects:?}");
        assert!(ws.covered(ME, now));
        assert!(!ws.covered(OTHER, now), "another seat's view doesn't have it at the edge");

        // The one before, in view: a gap, then the full-screen window, none
        // of it over that one's room.
        ws.reveal(ME, &windows[0], now, false);
        let xs: Vec<_> = ws.positions(ME, now).map(|(_, p)| p.x).collect();
        assert!(xs[1] >= xs[0] + width_on(OUT.0 - 40) + GAP, "{xs:?}");
        // Two full-screen side by side don't overlap either.
        assert!(ws.set_fullscreen(&windows[2], Some(true), now, false));
        ws.reveal(ME, &windows[2], now, false);
        let xs: Vec<_> = ws.positions(ME, now).map(|(_, p)| p.x).collect();
        assert_eq!(xs[2], 0);
        assert!(xs[1] + OUT.0 + GAP <= xs[2], "{xs:?}");
        assert!(ws.covered(ME, now));
        assert!(ws.set_fullscreen(&windows[2], Some(false), now, false));
        ws.reveal(ME, &windows[1], now, false);

        // Back: its column's size again, and nothing covers.
        assert!(ws.set_fullscreen(&windows[1], Some(false), now, false));
        assert!(!ws.set_fullscreen(&windows[1], Some(false), now, false), "already");
        assert_eq!(
            (windows[1].size.get(), windows[1].fullscreen.get()),
            (Some((width_on(OUT.0 - 40), OUT.1 - 2 * GAP)), false)
        );
        assert!(!ws.covered(ME, now));
    }

    #[test]
    fn dialogs_take_three_quarters_within_their_range() {
        let size = |w, h| Size::<i32, Logical>::from((w, h));
        let area = size(1316, 768);
        // No limits: 3/4 each way, a small dialog grown and a big one shrunk alike.
        assert_eq!(dialog_size(area, size(0, 0), size(0, 0)), size(987, 576));
        // A minimum past it wins; a maximum under it caps.
        assert_eq!(dialog_size(area, size(1100, 100), size(0, 0)), size(1100, 576));
        assert_eq!(dialog_size(area, size(0, 0), size(400, 0)), size(400, 576));
        // Fixed size (min == max) keeps its own.
        assert_eq!(dialog_size(area, size(300, 150), size(300, 150)), size(300, 150));
        // But never past the area less its gaps (Steam's offers window).
        assert_eq!(dialog_size(area, size(706, 830), size(706, 830)), size(706, 768 - 2 * GAP));
        assert_eq!(dialog_size(area, size(2000, 0), size(0, 0)), size(1316 - 2 * GAP, 576));
    }

    #[test]
    fn a_float_taller_than_the_area_shows_its_top() {
        let now = Instant::now();
        let (mut ws, _) = workspace(1, now);
        // An app that kept a size taller than the screen: its top in the
        // area, not centered off both edges.
        let tall = fake(9);
        tall.configure((300, OUT.1 + 60).into(), false);
        ws.add_float(tall, None);
        let (_, rect) = ws.targets().find(|(w, _)| w.id == 9).unwrap();
        assert_eq!(rect.loc.y, GAP);
    }

    #[test]
    fn fixed_size_windows_are_dialogs() {
        let size = |w, h| Size::<i32, Logical>::from((w, h));
        let area = size(1316, 768);
        assert!(fixed_dialog(area, size(708, 262), size(708, 262)), "polkit's prompt");
        assert!(fixed_dialog(area, size(706, 830), size(706, 830)), "Steam's offers window, taller than the area");
        assert!(!fixed_dialog(area, size(0, 0), size(0, 0)), "no limits");
        assert!(!fixed_dialog(area, size(611, 327), size(0, 0)), "a minimum only");
        assert!(!fixed_dialog(area, size(300, 150), size(300, 400)), "a range");
        assert!(!fixed_dialog(area, size(1281, 720), size(1281, 720)), "a game's window gets a column");
    }

    #[test]
    fn smaller_windows_are_centered() {
        let room = Rectangle::<i32, Logical>::new((0, 0).into(), (1366, 768).into());
        let fit = |w, h| fit_in(room, Size::from((w, h)));
        assert_eq!(fit(0, 0), room, "no limit: all of it");
        assert_eq!(fit(1281, 720), Rectangle::new((42, 24).into(), (1281, 720).into()), "a game's fixed window");
        assert_eq!(fit(1366, 0), room, "a limit it fills");
        assert_eq!(fit(2000, 600), Rectangle::new((0, 84).into(), (1366, 600).into()), "one way only");
    }

    #[test]
    fn a_window_short_of_its_column_is_centered() {
        let now = Instant::now();
        let (ws, windows) = workspace(1, now);
        let (_, room) = ws.targets().next().unwrap();
        // foot commits whole character cells: 7 px short across, 8 down.
        windows[0].size.set(Some((room.size.w - 7, room.size.h - 8)));
        let (_, placed) = ws.targets().next().unwrap();
        assert_eq!(placed.loc, room.loc + Point::from((3, 4)), "the slack split on both sides");
        assert_eq!(placed.size, Size::from((room.size.w - 7, room.size.h - 8)));
        // Brave rounding its scale up a pixel: bigger is cut to the room, not moved.
        windows[0].size.set(Some((room.size.w + 1, room.size.h + 1)));
        assert_eq!(ws.targets().next().unwrap().1, room);
    }

    #[test]
    fn extension_windows_are_dialogs() {
        assert!(extension_window("brave-nngceckbapebfimnlniiiahkandclblb-Default"), "Bitwarden in Brave");
        assert!(extension_window("chrome-nngceckbapebfimnlniiiahkandclblb-Profile_1"));
        assert!(!extension_window("brave-origin"));
        assert!(!extension_window("dev.zed.Zed"));
        assert!(!extension_window("brave-nngceckbapebfimnlniiiahkandclblz-Default"), "z is not an id letter");
    }
}

mod animation {
    use std::time::{Duration, Instant};

    use wm::layout::{Anim, DURATION};

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn starts_still() {
        let a = Anim::new(5.0);
        let now = Instant::now();
        assert_eq!(a.value(now), 5.0);
        assert!(a.is_done(now));
    }

    #[test]
    fn moves_to_its_target_and_stops() {
        let t0 = Instant::now();
        let mut a = Anim::new(0.0);
        a.set(100.0, t0, true);
        assert_eq!(a.value(t0), 0.0);
        let half = a.value(at(t0, DURATION.as_millis() as u64 / 2));
        assert!(half > 50.0 && half < 100.0, "eases out: past halfway at half time, got {half}");
        assert!(!a.is_done(at(t0, 10)));
        let end = t0 + DURATION;
        assert_eq!(a.value(end), 100.0);
        assert!(a.is_done(end));
        assert_eq!(a.value(at(t0, 10_000)), 100.0);
    }

    #[test]
    fn never_goes_backwards_when_retargeted() {
        // A second change mid-way continues from where it is, not from the
        // first start: what used to make scroll's animations jump.
        let t0 = Instant::now();
        let mut a = Anim::new(0.0);
        a.set(100.0, t0, true);
        let t1 = at(t0, 100);
        let before = a.value(t1);
        a.set(200.0, t1, true);
        assert_eq!(a.value(t1), before);
        let mut last = before;
        // until the second change's whole animation is over
        for ms in (100..=100 + DURATION.as_millis() as u64 + 50).step_by(10) {
            let v = a.value(at(t0, ms));
            assert!(v >= last, "went back from {last} to {v} at {ms}ms");
            last = v;
        }
        assert_eq!(last, 200.0);
    }

    #[test]
    fn same_target_doesnt_restart() {
        let t0 = Instant::now();
        let mut a = Anim::new(0.0);
        a.set(100.0, t0, true);
        let t1 = at(t0, 200);
        let v = a.value(t1);
        a.set(100.0, t1, true);
        assert_eq!(a.value(t1), v);
        assert!(a.is_done(t0 + DURATION));
    }

    #[test]
    fn unanimated_jumps() {
        let t0 = Instant::now();
        let mut a = Anim::new(0.0);
        a.set(100.0, t0, false);
        assert_eq!(a.value(t0), 100.0);
        assert!(a.is_done(t0));
    }

    #[test]
    fn finish_stops_at_the_target() {
        let t0 = Instant::now();
        let mut a = Anim::new(0.0);
        a.set(100.0, t0, true);
        a.finish();
        assert_eq!(a.value(t0), 100.0);
        assert!(a.is_done(t0));
    }
}

mod screens {
    use smithay::output::{Mode, Output, PhysicalProperties, Subpixel};
    use wm::state::{ConnectorId, Screen, ScreenId, WorkspaceId, identity, identity_of, returning};

    fn output(connector: &str, make: &str, model: &str, serial: &str) -> Output {
        Output::new(
            connector.into(),
            PhysicalProperties {
                size: (0, 0).into(),
                subpixel: Subpixel::Unknown,
                make: make.into(),
                model: model.into(),
                serial_number: serial.into(),
            },
        )
    }

    fn screen(id: u32, output: Output) -> Screen {
        let identity = identity_of(&output, []);
        Screen::new(ScreenId(id), identity, output, vec![WorkspaceId(1)])
    }

    #[test]
    fn identity_is_make_model_serial() {
        assert_eq!(identity("Dell", "U2720Q", "ABC123", "DP-1", false), "Dell U2720Q ABC123");
    }

    #[test]
    fn without_a_serial_the_connector_tells_them_apart() {
        assert_eq!(identity("BOE", "0x0BCA", "", "eDP-1", false), "BOE 0x0BCA @eDP-1");
    }

    #[test]
    fn an_identical_twin_gets_its_connector() {
        let connected = [screen(1, output("DP-1", "Dell", "U2720Q", "0"))];
        assert_eq!(connected[0].identity, "Dell U2720Q 0");
        let twin = output("DP-2", "Dell", "U2720Q", "0");
        assert_eq!(identity_of(&twin, &connected), "Dell U2720Q 0 @DP-2");
    }

    #[test]
    fn a_floating_screen_comes_back_on_any_port() {
        let floating = [screen(1, output("DP-1", "Dell", "U2720Q", "0"))];
        let back = output("HDMI-A-1", "Dell", "U2720Q", "0");
        let id = identity_of(&back, []);
        assert_eq!(returning(&id, &floating), Some(ScreenId(1)));
        assert_eq!(returning("Samsung X 1", &floating), None, "never seen");
    }

    #[test]
    fn a_returning_monitor_is_what_the_screen_draws_on() {
        // Plugged back in, a monitor is a new `Output`: the screen's space has
        // to hold that one, or nothing renders on it.
        let mut s = screen(1, output("DP-1", "Dell", "U2720Q", "1"));
        let back = output("HDMI-A-1", "Dell", "U2720Q", "1");
        s.set_output(back.clone());
        assert_eq!(s.output, back);
        assert_eq!(s.space.outputs().collect::<Vec<_>>(), vec![&back]);
    }

    #[test]
    fn gpu_renumbering_preserves_a_monitor_without_a_serial() {
        let before = output("card1-Virtual-1", "Red Hat", "QEMU", "");
        before.user_data().insert_if_missing(|| ConnectorId("pci-0000:00:01.0-Virtual-1".into()));
        let floating = [screen(1, before)];
        let back = output("card0-Virtual-1", "Red Hat", "QEMU", "");
        back.user_data().insert_if_missing(|| ConnectorId("pci-0000:00:01.0-Virtual-1".into()));
        assert_eq!(returning(&identity_of(&back, []), &floating), Some(ScreenId(1)));
        let other_gpu = output("card1-Virtual-1", "Red Hat", "QEMU", "");
        other_gpu.user_data().insert_if_missing(|| ConnectorId("pci-0000:00:02.0-Virtual-1".into()));
        assert_eq!(returning(&identity_of(&other_gpu, []), &floating), None);
    }

    #[test]
    fn size_follows_mode_scale_and_rotation() {
        let s = screen(1, output("DP-1", "Dell", "U2720Q", "1"));
        assert_eq!(s.size(), (1280, 720).into(), "no mode yet: a default");
        let mode = Mode { size: (3840, 2160).into(), refresh: 60_000 };
        s.output.change_current_state(Some(mode), None, Some(smithay::output::Scale::Integer(2)), None);
        assert_eq!(s.size(), (1920, 1080).into());
        s.output.change_current_state(None, Some(smithay::utils::Transform::_90), None, None);
        assert_eq!(s.size(), (1080, 1920).into());
    }
}

mod ipc {
    use wm::{
        input::Action,
        ipc::{Command, Request, parse, remote::Button},
        layout::Direction,
    };

    fn ok(line: &str) -> Request {
        parse(line).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    #[test]
    fn commands() {
        assert_eq!(ok("tree").command, Command::Tree);
        assert_eq!(ok("subscribe").command, Command::Subscribe);
        assert_eq!(ok("focus left").command, Command::Action(Action::Focus(Direction::Left)));
        assert_eq!(ok("move right").command, Command::Action(Action::Move(Direction::Right)));
        assert_eq!(ok("workspace 1").command, Command::Action(Action::Workspace(0)));
        assert_eq!(ok("workspace 0").command, Command::Action(Action::AiWorkspace));
        assert_eq!(ok("move-to-workspace 9").command, Command::Action(Action::MoveToWorkspace(8, false)));
        assert_eq!(ok("move-to-workspace 2 follow").command, Command::Action(Action::MoveToWorkspace(1, true)));
        assert_eq!(ok("focus first").command, Command::Action(Action::FocusEnd(false)));
        assert_eq!(ok("focus last").command, Command::Action(Action::FocusEnd(true)));
        assert_eq!(ok("reload").command, Command::Action(Action::Reload));
        assert_eq!(ok("animations off").command, Command::Action(Action::Animations(Some(false))));
        assert_eq!(ok("animations").command, Command::Action(Action::Animations(None)));
        assert_eq!(ok("spawn foot -e  htop").command, Command::Action(Action::Spawn("foot -e htop".into())));
        assert_eq!(ok("restart").command, Command::Action(Action::Restart));
        assert_eq!(ok("stats").command, Command::Stats(false));
        assert_eq!(ok("stats peek").command, Command::Stats(true));
        assert_eq!(ok("pointer 10 20.5").command, Command::Pointer(10.0, 20.5));
        assert_eq!(ok("click").command, Command::Click(Button::Left, None, 1));
        assert_eq!(ok("click 1 2").command, Command::Click(Button::Left, Some((1.0, 2.0)), 1));
        assert_eq!(ok("click right 1 2").command, Command::Click(Button::Right, Some((1.0, 2.0)), 1));
        assert_eq!(ok("double-click middle").command, Command::Click(Button::Middle, None, 2));
        assert_eq!(ok("drag 1 2 3 4").command, Command::Drag((1.0, 2.0), (3.0, 4.0)));
        assert_eq!(ok("scroll 0 -3").command, Command::Scroll((0.0, -3.0), None));
        assert_eq!(ok("scroll 1 0 5 6").command, Command::Scroll((1.0, 0.0), Some((5.0, 6.0))));
        assert_eq!(ok("key ctrl+shift+t").command, Command::Key("ctrl+shift+t".into()));
        assert_eq!(ok("type hello,  world \n").command, Command::Type("hello,  world ".into()));
        assert_eq!(ok("seat 1 type  two spaces").command, Command::Type(" two spaces".into()));
        assert_eq!(ok("type").command, Command::Type(String::new()));
        assert_eq!(ok("focus-window 12").command, Command::FocusWindow(12));
        assert_eq!(ok("focus previous").command, Command::Action(Action::FocusPrevious));
        assert_eq!(ok("  close \n").command, Command::Action(Action::Close));
        assert_eq!(ok("take-workspace 7").command, Command::TakeWorkspace(7));
        assert_eq!(ok("screen-new").command, Command::ScreenNew);
        assert_eq!(ok("screen-remove 2").command, Command::ScreenRemove(2));
        assert_eq!(ok("screen-add 2").command, Command::ScreenAdd(2));
        assert_eq!(ok("pause 1").command, Command::Pause(1, None));
        assert_eq!(ok("seat 1 busy").command, Command::Busy);
        assert_eq!(ok("seat 0 pause 1 off").command, Command::Pause(1, Some(false)));
        assert_eq!(ok("pause 2 on").command, Command::Pause(2, Some(true)));
    }

    #[test]
    fn seat_prefix() {
        assert_eq!(ok("focus left").seat, None);
        let r = ok("seat 1 click 5 6");
        assert_eq!(r.seat, Some(1));
        assert_eq!(r.command, Command::Click(Button::Left, Some((5.0, 6.0)), 1));
    }

    #[test]
    fn errors() {
        for line in [
            "",
            "seat",
            "seat x tree",
            "seat 1",
            "fly",
            "focus up",
            "focus",
            "move-to-workspace 0",
            "workspace 10",
            "workspace x",
            "animations maybe",
            "pointer 1",
            "click 1",
            "spawn",
            "tree now",
            "take-workspace",
            "take-workspace x",
            "screen-new 1",
            "screen-remove",
            "screen-add x",
            "click up",
            "click left 1",
            "drag 1 2 3",
            "scroll 1",
            "scroll a b",
            "key",
            "key a b",
            "focus-window",
            "focus-window x",
            "pause",
            "pause x",
            "pause 1 maybe",
            "busy now",
        ] {
            assert!(parse(line).is_err(), "{line:?} should fail");
        }
    }

    mod requests {
        use std::{
            io::Write,
            os::unix::net::UnixStream,
            thread,
            time::{Duration, Instant},
        };

        use wm::ipc::{MAX_LINE, TIMEOUT, read_request};

        #[test]
        fn a_line() {
            let (mut client, server) = UnixStream::pair().unwrap();
            client.write_all(b"seat 1 tree\nmore").unwrap();
            assert_eq!(read_request(&server).unwrap(), "seat 1 tree");
        }

        #[test]
        fn a_slow_drip_runs_out_of_time() {
            let (mut client, server) = UnixStream::pair().unwrap();
            let drip = thread::spawn(move || {
                for _ in 0..30 {
                    if client.write_all(b"t").is_err() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
            });
            let start = Instant::now();
            assert!(read_request(&server).is_err());
            assert!(start.elapsed() < TIMEOUT + Duration::from_millis(200), "took {:?}", start.elapsed());
            drop(server);
            drip.join().unwrap();
        }

        #[test]
        fn an_endless_line_is_cut_off() {
            let (mut client, server) = UnixStream::pair().unwrap();
            client.write_all(&vec![b'x'; MAX_LINE * 2]).unwrap();
            assert!(read_request(&server).is_err());
        }
    }
}

mod events {
    use serde_json::json;
    use wm::ipc::{Snapshot, diff};

    fn snapshot(items: &[(&'static str, u64, serde_json::Value)]) -> Snapshot {
        items.iter().map(|(kind, id, v)| ((*kind, *id), v.clone())).collect()
    }

    #[test]
    fn everything_is_new_at_first() {
        let now = snapshot(&[("seat", 0, json!({"id": 0, "number": 1}))]);
        assert_eq!(diff(&Snapshot::new(), &now), vec![json!({"event": "seat", "change": "new", "id": 0, "number": 1})]);
    }

    #[test]
    fn only_changes_are_told() {
        let old = snapshot(&[
            ("seat", 0, json!({"id": 0, "number": 1})),
            ("seat", 1, json!({"id": 1, "number": 2})),
            ("window", 7, json!({"id": 7, "title": "a"})),
        ]);
        let new = snapshot(&[
            ("seat", 0, json!({"id": 0, "number": 1})),
            ("seat", 1, json!({"id": 1, "number": 4})),
            ("window", 8, json!({"id": 8, "title": "b"})),
        ]);
        assert_eq!(
            diff(&old, &new),
            vec![
                json!({"event": "seat", "change": "change", "id": 1, "number": 4}),
                json!({"event": "window", "change": "new", "id": 8, "title": "b"}),
                json!({"event": "window", "change": "gone", "id": 7}),
            ]
        );
        assert!(diff(&new, &new).is_empty());
    }
}

mod options {
    use super::load;
    use smithay::input::keyboard::{Keysym, ModifiersState, keysyms};
    use wm::{
        Backend, Command, Config, Flags, Modifier,
        input::{Action, bindings::Bindings},
        layout::Direction,
    };

    fn args(s: &str) -> Result<Command, String> {
        Config::from_args(s.split_whitespace().map(String::from))
    }

    #[test]
    fn options() {
        assert_eq!(Config::default().backend, Backend::Winit);
        let Ok(Command::Run(c)) = args("--mod super --seats 3 -c foot") else { panic!() };
        assert_eq!(c.modifier, Modifier::Super);
        assert_eq!(c.seats, 3);
        assert_eq!(c.command.as_deref(), Some("foot"));
        assert!(matches!(args("--backend drm"), Ok(Command::Run(c)) if c.backend == Backend::Drm));
        assert!(matches!(args("--backend winit"), Ok(Command::Run(c)) if c.backend == Backend::Winit));
        for bad in [
            "--seats 0",
            "--seats",
            "--mod hyper",
            "--terminal foot",
            "--what",
            "--backend",
            "--backend tty",
            "--config",
            "--session",
            "--restore",
        ] {
            assert!(args(bad).is_err(), "{bad}");
        }
        let Ok(Command::Run(c)) = args("--session /tmp/s.json --restore") else { panic!() };
        assert_eq!(c.flags.session.as_deref(), Some(std::path::Path::new("/tmp/s.json")));
        assert!(c.flags.restore);
        let Ok(Command::Run(c)) = args("--session /tmp/s.json") else { panic!() };
        assert!(!c.flags.restore);
    }

    #[test]
    fn uncaptured_layers_are_namespaces() {
        assert!(Config::default().uncaptured_layers.is_empty());
        let config = load(r#"{"uncaptured_layers":["misu-notifications"]}"#, Flags::default()).unwrap();
        assert_eq!(config.uncaptured_layers, ["misu-notifications"]);
        assert!(load(r#"{"uncaptured_layers":"misu-notifications"}"#, Flags::default()).is_err());
        assert!(load(r#"{"uncaptured_layers":[1]}"#, Flags::default()).is_err());
    }

    #[test]
    fn dedicated_ai_workspace_needs_seat_one() {
        assert!(!Config::default().ai_workspace);
        assert!(load(r#"{"ai_workspace":true}"#, Flags::default()).unwrap().ai_workspace);
        assert!(load(r#"{"ai_workspace":true,"seats":1}"#, Flags::default()).is_err());
        assert!(load(r#"{"ai_workspace":"true"}"#, Flags::default()).is_err());
    }

    #[test]
    fn colors_come_from_wm_then_the_file() {
        let colors = Config::default().colors;
        assert_eq!(colors.seat(0), [242.0 / 255.0, 242.0 / 255.0, 242.0 / 255.0, 1.0]);
        assert_eq!(colors.seat(4), colors.seat(0), "round again past the end");
        let parse = |source: &str| load(source, Flags::default());
        let c = parse(r##"{"colors":{"seats":["#ff0000","#00ff0080"]}}"##).unwrap();
        assert_eq!(
            (c.colors.seat(0), c.colors.seat(1), c.colors.seat(2)),
            ([1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 128.0 / 255.0], [1.0, 0.0, 0.0, 1.0])
        );
        assert_eq!(c.colors.inactive, colors.inactive, "the default where the file says nothing");
        for bad in [
            r#"{"colors":{"seats":["red"]}}"#,
            r##"{"colors":{"inactive":"#12345"}}"##,
            r#"{"colors":{"border":2}}"#,
            r#"{"colors":[]}"#,
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn input_settings_come_from_wm_then_the_file() {
        use smithay::reexports::input::ClickMethod;
        let input = Config::default().input;
        assert_eq!(
            (input.keyboard.layout.as_str(), input.keyboard.repeat_rate, input.keyboard.repeat_delay),
            ("us", 25, 600)
        );
        assert!(!input.focus_follows_mouse);
        assert_eq!(input.touchpad.tap, None, "libinput's default unless set");
        let parse = |source: &str| load(source, Flags::default());
        let c = parse(
            r#"{"input": {"keyboard": {"layout": "es", "repeat_rate": 40}, "focus_follows_mouse": true,
                "touchpad": {"tap": true, "natural_scroll": true, "click_method": "clickfinger"}, "mouse": {"accel_speed": -0.5}}}"#,
        )
        .unwrap();
        let i = &c.input;
        assert_eq!((i.keyboard.layout.as_str(), i.keyboard.repeat_rate, i.keyboard.repeat_delay), ("es", 40, 600));
        assert!(i.focus_follows_mouse);
        assert_eq!(
            (i.touchpad.tap, i.touchpad.natural_scroll, i.touchpad.click_method),
            (Some(true), Some(true), Some(ClickMethod::Clickfinger))
        );
        assert_eq!((i.mouse.accel_speed, i.mouse.tap), (Some(-0.5), None));
        for bad in [
            r#"{"input": {"keyboard": {"repeat_rate": 0}}}"#,
            r#"{"input": {"touchpad": {"tap": "yes"}}}"#,
            r#"{"input": {"mouse": {"accel_speed": 2}}}"#,
            r#"{"input": {"touchpad": {"click_method": "both"}}}"#,
            r#"{"input": {"pen": {}}}"#,
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn x11_apps_are_on_unless_the_file_says_no() {
        assert!(Config::default().xwayland);
        assert!(!load(r#"{"xwayland": false}"#, Flags::default()).unwrap().xwayland);
        assert!(load(r#"{"xwayland": "no"}"#, Flags::default()).is_err());
    }

    #[test]
    fn device_configuration_routes_names_and_validates_seats() {
        let parse = |source: &str, seats| load(source, Flags { seats: Some(seats), ..Default::default() });
        let c = parse(r#"{"devices":{"USB Keyboard":2,"USB Mouse":1}}"#, 3).unwrap();
        assert_eq!(c.device_seat("USB Keyboard"), 2);
        assert_eq!(c.device_seat("USB Mouse"), 1);
        assert_eq!(c.device_seat("usb mouse"), 0);
        assert_eq!(c.device_seat("unconfigured"), 0);
        for bad in [
            r#"{"devices":{"USB Keyboard":3}}"#,
            r#"{"devices":{"USB Keyboard":-1}}"#,
            r#"{"devices":{"USB Keyboard":"1"}}"#,
            r#"{"devices":{"USB Keyboard":1.5}}"#,
            r#"{"devices":{" ":1}}"#,
            r#"{"devices":[]}"#,
            r#"{"device":{}}"#,
            "[]",
            "invalid",
        ] {
            assert!(parse(bad, 3).is_err(), "{bad}");
        }
        assert!(parse("{}", 1).is_ok());
        let missing = std::env::temp_dir().join(format!("wm-missing-config-{}.json", std::process::id()));
        assert!(Config::from_args(["--config".into(), missing.to_string_lossy().into_owned()]).is_err());
    }

    #[test]
    fn msg_passes_the_rest_through() {
        assert_eq!(
            args("msg seat 1 focus left"),
            Ok(Command::Msg(vec!["seat".into(), "1".into(), "focus".into(), "left".into()]))
        );
    }

    fn mods(alt: bool, logo: bool, shift: bool) -> ModifiersState {
        ModifiersState { alt, logo, shift, ..Default::default() }
    }

    fn sym(raw: u32) -> Keysym {
        Keysym::new(raw)
    }

    #[test]
    fn default_bindings() {
        // Nested, Mod is Alt (the host keeps Super); on real hardware, Super.
        let c = Config::default();
        assert_eq!(c.modifier, Modifier::Alt);
        let b = &c.bindings;
        assert_eq!(
            b.get(&mods(true, false, false), sym(keysyms::KEY_Return)),
            Some(&[Action::Spawn("foot".into())][..])
        );
        assert_eq!(
            b.get(&mods(true, false, false), sym(keysyms::KEY_Left)),
            Some(&[Action::Focus(Direction::Left)][..])
        );
        // Shift+3 comes unshifted, as 3.
        assert_eq!(b.get(&mods(true, false, true), sym(keysyms::KEY_3)), Some(&[Action::MoveToWorkspace(2, true)][..]));
        // Other modifiers, or none, go to the client.
        assert_eq!(b.get(&mods(false, true, false), sym(keysyms::KEY_Return)), None);
        assert_eq!(b.get(&mods(false, false, false), sym(keysyms::KEY_Return)), None);
        assert_eq!(
            b.get(&ModifiersState { alt: true, ctrl: true, ..Default::default() }, sym(keysyms::KEY_Return)),
            None
        );
        let drm = load("{}", Flags { backend: Some(Backend::Drm), ..Default::default() }).unwrap();
        assert_eq!(drm.modifier, Modifier::Super);
        assert!(drm.bindings.get(&mods(false, true, false), sym(keysyms::KEY_Return)).is_some());
    }

    #[test]
    fn config_file_goes_over_defaults_and_flags_over_it() {
        let source = r#"{"modifier":"super","seats":3,"startup":["mako"],
            "bindings":{"Mod+Return":"spawn foot","mod+W":null,"Mod+Shift+q":"close; focus left","Ctrl+Alt+Delete":"quit"}}"#;
        let c = load(source, Flags::default()).unwrap();
        assert_eq!((c.modifier, c.seats, c.startup.clone()), (Modifier::Super, 3, vec!["mako".to_string()]));
        let b = &c.bindings;
        let sup = mods(false, true, false);
        assert_eq!(b.get(&sup, sym(keysyms::KEY_Return)), Some(&[Action::Spawn("foot".into())][..]));
        assert_eq!(b.get(&sup, sym(keysyms::KEY_w)), None, "unbound, whatever the spelling");
        assert_eq!(
            b.get(&mods(false, true, true), sym(keysyms::KEY_q)),
            Some(&[Action::Close, Action::Focus(Direction::Left)][..])
        );
        let ctrl_alt = ModifiersState { ctrl: true, alt: true, ..Default::default() };
        assert_eq!(b.get(&ctrl_alt, sym(keysyms::KEY_Delete)), Some(&[Action::Quit][..]));
        assert!(b.get(&sup, sym(keysyms::KEY_1)).is_some(), "the defaults stay");
        // Flags win.
        let c = load(source, Flags { modifier: Some(Modifier::Alt), seats: Some(1), ..Default::default() }).unwrap();
        assert_eq!((c.modifier, c.seats), (Modifier::Alt, 1));
        assert!(c.bindings.get(&mods(true, false, false), sym(keysyms::KEY_Return)).is_some());
    }

    #[test]
    fn bad_bindings_are_errors() {
        for bad in [
            r#"{"bindings":{"Mod+Nokey":"close"}}"#,
            r#"{"bindings":{"Hyper+a":"close"}}"#,
            r#"{"bindings":{"Mod+":"close"}}"#,
            r#"{"bindings":{"Mod+a":"fly"}}"#,
            r#"{"bindings":{"Mod+a":"tree"}}"#,
            r#"{"bindings":{"Mod+a":"seat 1 close"}}"#,
            r#"{"bindings":{"Mod+a":""}}"#,
            r#"{"bindings":{"Mod+a":1}}"#,
            r#"{"bindings":[]}"#,
            r#"{"modifier":"hyper"}"#,
            r#"{"seats":0}"#,
            r#"{"startup":"foot"}"#,
        ] {
            assert!(load(bad, Flags::default()).is_err(), "{bad}");
        }
        assert!(Bindings::new([("Mod+a", "close;;focus left")], Modifier::Alt).is_ok());
        assert!(load(r#"{"locked_bindings":"XF86AudioMute"}"#, Flags::default()).is_err());
        assert!(load(r#"{"locked_bindings":["Hyper+a"]}"#, Flags::default()).is_err());
    }

    #[test]
    fn locked_bindings_are_combos() {
        let c = load(r#"{"locked_bindings":["XF86AudioMute", "Mod+Shift+p"]}"#, Flags::default()).unwrap();
        let mute = wm::input::bindings::pressed(&mods(false, false, false), sym(keysyms::KEY_XF86AudioMute));
        let combo = wm::input::bindings::pressed(&mods(true, false, true), sym(keysyms::KEY_P));
        assert!(c.locked_bindings.contains(&mute) && c.locked_bindings.contains(&combo));
        assert!(
            !c.locked_bindings
                .contains(&wm::input::bindings::pressed(&mods(true, false, false), sym(keysyms::KEY_Return)))
        );
    }
}

mod frame_stats {
    use std::time::Instant;
    use wm::backend::FrameStats;

    #[test]
    fn counts_refreshes_between_frames_and_starts_over() {
        let mut stats = FrameStats::default();
        stats.shown(None, None); // the first frame: no gap yet
        for gap in [1, 1, 2, 3, 5, 30] {
            stats.shown(Some(gap), Some(Instant::now()));
        }
        let taken = stats.take(false);
        assert_eq!(taken["frames"], 7);
        // 30 refreshes apart is idle time, not a miss.
        assert_eq!(taken["gaps"], serde_json::json!({"1": 2, "2": 1, "3": 1, "4+": 1}));
        assert_eq!(stats.take(false)["frames"], 0, "taking starts over");
    }

    #[test]
    fn peek_keeps_the_count_and_the_last_minute_outlives_a_reset() {
        let mut stats = FrameStats::default();
        for gap in [1, 1, 2] {
            stats.shown(Some(gap), None);
        }
        stats.drew(std::time::Duration::from_millis(2));
        let peeked = stats.take(true);
        assert_eq!(peeked["frames"], 3);
        assert_eq!(peeked["draw_ms"]["max"], 2.0);
        assert_eq!(stats.take(false)["frames"], 3, "peeking left it running");
        let after = stats.take(false);
        assert_eq!(after["frames"], 0, "taking started it over");
        assert_eq!(after["last_minute"]["frames"], 3, "the last minute stays");
        assert_eq!(after["last_minute"]["gaps"]["2"], 1);
    }
}

mod input {
    use wm::input::{clamp_pointer, virtual_terminal};

    #[test]
    fn vt_shortcuts_belong_to_drm() {
        use smithay::input::keyboard::{Keysym, ModifiersState, keysyms};
        use wm::Backend;
        let mods = ModifiersState { ctrl: true, alt: true, ..Default::default() };
        for (sym, vt) in [(keysyms::KEY_F1, 1), (keysyms::KEY_F12, 12)] {
            assert_eq!(virtual_terminal(Backend::Drm, &mods, Keysym::new(sym)), Some(vt));
            assert_eq!(virtual_terminal(Backend::Winit, &mods, Keysym::new(sym)), None);
        }
        assert_eq!(virtual_terminal(Backend::Drm, &mods, Keysym::new(keysyms::KEY_F13)), None);
        assert_eq!(virtual_terminal(Backend::Drm, &ModifiersState::default(), Keysym::new(keysyms::KEY_F1)), None);
    }

    #[test]
    fn keyboards_keep_seats_and_sources_separate() {
        use smithay::{
            backend::input::{InputTime, KeyState},
            input::keyboard::{KeyboardSource, Keysym, keysyms},
            reexports::{calloop::EventLoop, wayland_server::Display},
        };
        use wm::{Backend, Config, state::State};
        if !isolated("input::keyboards_keep_seats_and_sources_separate") {
            return;
        }
        let mut event_loop = EventLoop::try_new().unwrap();
        let mut state = State::new(
            &mut event_loop,
            Display::new().unwrap(),
            Config { backend: Backend::Drm, ..Default::default() },
        );
        let keyboard = state.seats[0].seat.get_keyboard().unwrap();
        let key = |sym| keyboard.keycode_for_keysym(Keysym::new(sym)).unwrap();
        let source = KeyboardSource::new_auxiliary();
        let other = KeyboardSource::new_auxiliary();
        let time = InputTime::from_millis(1);
        let (ctrl, alt, f1, a) =
            (key(keysyms::KEY_Control_L), key(keysyms::KEY_Alt_L), key(keysyms::KEY_F1), key(keysyms::KEY_a));
        for code in [ctrl, alt] {
            assert_eq!(state.keyboard_input(0, source, code, KeyState::Pressed, time), None);
        }
        assert_eq!(state.keyboard_input(0, source, f1, KeyState::Pressed, time), Some(1));
        assert!(state.seats[0].intercepted_keys.contains(&f1));
        for code in [ctrl, alt, f1] {
            assert_eq!(state.keyboard_input(0, source, code, KeyState::Released, time), None);
        }
        assert!(state.seats[0].intercepted_keys.is_empty());
        assert!(keyboard.pressed_keys().is_empty());
        for device in [source, other] {
            state.keyboard_input(0, device, a, KeyState::Pressed, time);
        }
        keyboard.release_source(&mut state, source);
        assert!(keyboard.pressed_keys().contains(&a));
        assert!(state.seats[1].seat.get_keyboard().unwrap().pressed_keys().is_empty());
        keyboard.release_source(&mut state, other);
        assert!(keyboard.pressed_keys().is_empty());
        state.config.backend = Backend::Winit;
        for code in [ctrl, alt, f1] {
            assert_eq!(state.keyboard_input(1, source, code, KeyState::Pressed, time), None);
        }
        assert!(state.seats[1].intercepted_keys.is_empty());
    }

    #[test]
    fn screens_go_in_the_configs_order_and_panels_turn_off_with_the_lid() {
        use smithay::reexports::{calloop::EventLoop, wayland_server::Display};
        use wm::{
            Backend, Config, screens,
            state::{State, new_output},
        };
        if !isolated("input::screens_go_in_the_configs_order_and_panels_turn_off_with_the_lid") {
            return;
        }
        let order = screens::parse(
            &serde_json::json!([{"match": "HDMI-A-1"}, {"match": "eDP-1"}, {"match": "DP-9", "off": true}]),
        )
        .unwrap();
        let mut event_loop = EventLoop::try_new().unwrap();
        let mut state = State::new(
            &mut event_loop,
            Display::new().unwrap(),
            Config { backend: Backend::Drm, screens: order, ..Default::default() },
        );
        let panel = state.add_screen(new_output("card1-eDP-1", "panel", "1", (1366, 768).into()));
        let other = state.add_screen(new_output("card1-DP-2", "other", "2", (800, 600).into()));
        let tv = state.add_screen(new_output("card1-HDMI-A-1", "tv", "3", (1920, 1080).into()));
        // Configured ones in the list's order, then the rest as plugged.
        assert_eq!(state.connected, vec![tv, panel, other]);
        assert!(state.screen_off("card1-DP-9", "") && !state.screen_off("card1-eDP-1", ""));
        state.set_lid(true);
        assert!(state.screen_off("card1-eDP-1", "") && !state.screen_off("card1-HDMI-A-1", ""));
        assert_eq!(state.screen_generation, 1);
        state.config.screens.swap(0, 1);
        state.order_screens();
        assert_eq!(state.connected, vec![panel, tv, other]);
    }

    /// Idle inhibit holds the seats on a workspace a screen shows, and no
    /// other seat.
    #[test]
    fn an_inhibitor_holds_the_seats_that_see_it() {
        use smithay::reexports::{calloop::EventLoop, wayland_server::Display};
        use wm::{
            Config,
            state::{State, new_output},
        };
        if !isolated("input::an_inhibitor_holds_the_seats_that_see_it") {
            return;
        }
        let mut event_loop = EventLoop::try_new().unwrap();
        let config = Config { seats: 3, ..Default::default() };
        let mut state = State::new(&mut event_loop, Display::new().unwrap(), config);
        let (first, second) = (state.seats[0].workspace, state.seats[1].workspace);
        assert!(state.seats_seeing(first).is_empty(), "no screen yet");
        let screen = state.add_screen(new_output("first", "virtual", "1", (800, 600).into()));
        assert_eq!(state.seats_seeing(first), [0]);
        assert!(state.seats_seeing(second).is_empty(), "seat 1's workspace isn't shown");
        state.seats.list[2].workspace = first;
        assert_eq!(state.seats_seeing(first), [0, 2], "a seat on the shown workspace sees it too");
        state.disconnect(screen);
        assert!(state.seats_seeing(first).is_empty(), "the screen is gone");
    }

    #[test]
    fn dedicated_ai_workspace_is_shared_without_moving_the_agent() {
        use smithay::reexports::{calloop::EventLoop, wayland_server::Display};
        use wm::{
            Config,
            input::Action,
            state::{State, new_output},
        };
        if !isolated("input::dedicated_ai_workspace_is_shared_without_moving_the_agent") {
            return;
        }
        let mut event_loop = EventLoop::try_new().unwrap();
        let config = Config { ai_workspace: true, ..Default::default() };
        let mut state = State::new(&mut event_loop, Display::new().unwrap(), config);
        let screen = state.add_screen(new_output("first", "virtual", "1", (800, 600).into()));
        let first = state.seats[0].workspace;
        let ai = state.seats[1].workspace;
        let regular = state.nth_workspace(0, 8).unwrap();
        assert_ne!(regular, ai);
        assert_eq!(state.tree()["screens"][0]["workspaces"].as_array().unwrap().len(), 9);
        assert_eq!(state.tree()["screens"][0]["ai_workspace"], ai.0);

        state.run(1, Action::Workspace(8));
        assert_eq!(state.seats[1].workspace, ai);
        assert!(state.take_workspace(1, first).is_err());
        state.run(0, Action::AiWorkspace);
        assert_eq!(state.shows(screen), ai);
        assert_eq!(state.screens[&screen].viewer, Some(0));

        let other = state.add_screen(new_output("second", "virtual", "2", (800, 600).into()));
        state.disconnect(screen);
        state.run(0, Action::AiWorkspace);
        assert_eq!(state.shows(other), ai);
        state.run(0, Action::Workspace(0));
        assert_ne!(state.shows(other), ai);
        assert_eq!(state.seats[1].workspace, ai);
    }

    #[test]
    fn every_agent_seat_keeps_its_own_workspace_and_shares_the_killswitch() {
        use smithay::reexports::{calloop::EventLoop, wayland_server::Display};
        use wm::{
            Config,
            input::Action,
            state::{State, new_output},
        };
        if !isolated("input::every_agent_seat_keeps_its_own_workspace_and_shares_the_killswitch") {
            return;
        }
        let mut event_loop = EventLoop::try_new().unwrap();
        let config = Config { ai_workspace: true, seats: 4, ..Default::default() };
        let mut state = State::new(&mut event_loop, Display::new().unwrap(), config);
        let screen = state.add_screen(new_output("first", "virtual", "1", (800, 600).into()));
        let homes: Vec<_> = (1..4).map(|s| state.seats[s].workspace).collect();
        assert_eq!(homes[0], state.ai_workspace.unwrap());
        assert!(homes[1] != homes[2] && !homes.contains(&state.seats[0].workspace));
        // None of them is a numbered workspace of the screen.
        assert_eq!(state.tree()["screens"][0]["workspaces"].as_array().unwrap().len(), 1);

        // Each stays on its own: no switching, no taking another's.
        for (i, seat) in (1..4).enumerate() {
            state.run(seat, Action::Workspace(0));
            state.run(seat, Action::AiWorkspace);
            assert_eq!(state.seats[seat].workspace, homes[i]);
            assert!(state.take_workspace(seat, homes[(i + 1) % 3]).is_err());
        }
        assert_eq!(state.shows(screen), state.seats[0].workspace);

        // One switch for every agent seat; the user's seat is its own.
        assert_eq!(state.set_paused(2, Some(true)), (vec![1, 2, 3], true));
        assert!((1..4).all(|s| state.seats[s].paused) && !state.seats[0].paused);
        assert_eq!(state.set_paused(1, None), (vec![1, 2, 3], false));
        assert!((0..4).all(|s| !state.seats[s].paused));
        assert_eq!(state.set_paused(0, Some(true)), (vec![0], true));
        assert!(!state.seats[1].paused);
    }

    /// Run `test` again in a child with its own socket directory, so a
    /// backend-free State doesn't change the environment of parallel tests.
    /// True in the child, which goes on with the test.
    fn isolated(test: &str) -> bool {
        if std::env::var_os("WM_TEST_INPUT_CHILD").is_some() {
            return true;
        }
        use std::os::unix::fs::PermissionsExt;
        let runtime = std::env::temp_dir().join(format!("wm-input-{}-{}", std::process::id(), test.len()));
        std::fs::create_dir(&runtime).unwrap();
        std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o700)).unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture"])
            .env("WM_TEST_INPUT_CHILD", "1")
            .env("XDG_RUNTIME_DIR", &runtime)
            .output()
            .unwrap();
        std::fs::remove_dir_all(runtime).unwrap();
        assert!(
            output.status.success(),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        false
    }

    #[test]
    fn bindings_run_for_the_pressing_seat() {
        use smithay::{
            backend::input::{InputTime, KeyState},
            input::keyboard::{KeyboardSource, Keysym, keysyms},
            reexports::{calloop::EventLoop, wayland_server::Display},
        };
        use wm::{Flags, state::State};
        if !isolated("input::bindings_run_for_the_pressing_seat") {
            return;
        }
        let config = super::load(
            r#"{"bindings":{"Mod+Shift+2":"animations off","Mod+a":"animations toggle"}}"#,
            Flags::default(),
        )
        .unwrap();
        let mut event_loop = EventLoop::try_new().unwrap();
        let mut state = State::new(&mut event_loop, Display::new().unwrap(), config);
        let keyboard = state.seats[1].seat.get_keyboard().unwrap();
        let key = |sym| keyboard.keycode_for_keysym(Keysym::new(sym)).unwrap();
        let (alt, shift, two, a) =
            (key(keysyms::KEY_Alt_L), key(keysyms::KEY_Shift_L), key(keysyms::KEY_2), key(keysyms::KEY_a));
        let time = InputTime::from_millis(1);
        let source = KeyboardSource::MAIN;
        let press = |state: &mut State, seat, codes: &[_], how| {
            for &code in codes {
                state.keyboard_input(seat, source, code, how, time);
            }
        };
        // Alt+Shift+2 (the keyboard gives "at" shifted; the binding still
        // matches) on seat 1: seat 1's animations go off, seat 0's stay.
        press(&mut state, 1, &[alt, shift, two], KeyState::Pressed);
        assert!(!state.seats[1].animate);
        assert!(state.seats[0].animate);
        assert!(state.seats[1].intercepted_keys.contains(&two), "the client doesn't get it");
        press(&mut state, 1, &[two, shift, alt], KeyState::Released);
        assert!(state.seats[1].intercepted_keys.is_empty());
        // Without the modifier the key is the client's.
        press(&mut state, 0, &[a], KeyState::Pressed);
        assert!(state.seats[0].animate && state.seats[0].intercepted_keys.is_empty());
        press(&mut state, 0, &[a], KeyState::Released);
        // With it, a toggle; then reload with no file: the default bindings.
        press(&mut state, 0, &[alt, a], KeyState::Pressed);
        assert!(!state.seats[0].animate);
        press(&mut state, 0, &[a, alt], KeyState::Released);
        state.config.flags.config = Some(std::path::PathBuf::new());
        state.reload();
        press(&mut state, 0, &[alt, a], KeyState::Pressed);
        assert!(!state.seats[0].animate, "Mod+a isn't bound by default");
    }

    #[test]
    fn physical_pointer_stays_inside_each_screen() {
        let size = (1280, 720).into();
        assert_eq!(clamp_pointer((-10.0, 900.0).into(), size), (0.0, 719.0).into());
        assert_eq!(clamp_pointer((1400.0, -1.0).into(), size), (1279.0, 0.0).into());
        assert_eq!(clamp_pointer((100.5, 200.25).into(), size), (100.5, 200.25).into());
        assert_eq!(clamp_pointer((10.0, 20.0).into(), (1, 1).into()), (0.0, 0.0).into());
    }
}

mod dmabuf {
    use smithay::{
        backend::{
            allocator::{Format, Fourcc, Modifier},
            drm::DrmNode,
        },
        reexports::{rustix::fs::makedev, wayland_server::Display},
    };
    use wm::{backend::dmabuf::DmabufSupport, state::State};

    #[test]
    fn gpu_global_is_withdrawn_and_recreated_on_return() {
        let display = Display::<State>::new().unwrap();
        let dh = display.handle();
        let mut support = DmabufSupport::default();
        let node = DrmNode::from_dev_id(makedev(226, 128)).unwrap();
        let format = Format { code: Fourcc::Argb8888, modifier: Modifier::Linear };
        assert!(support.enable(&dh, 1, Some(node), []).unwrap().is_none());
        assert_eq!(support.device, None, "no formats means no usable import device");
        let original = support.enable(&dh, 1, Some(node), [format]).unwrap().unwrap();
        assert_eq!(support.enable(&dh, 2, None, [format]).unwrap(), Some(original));
        assert_eq!(support.device, Some(1), "a second GPU must not replace a live global's importer");
        assert_eq!(support.disable(&dh), Some(original));
        assert_eq!(support.device, None);
        assert!(support.disable(&dh).is_none());
        let returned = support.enable(&dh, 2, Some(node), [format]).unwrap().unwrap();
        assert_ne!(returned, original, "returning GPUs publish fresh bindings");
        assert_eq!(support.device, Some(2));
        support.state.destroy_global::<State>(&dh, original);
        let live = support.disable(&dh).unwrap();
        support.state.destroy_global::<State>(&dh, live);
    }
}

mod draw_clock {
    use std::time::Duration;
    use wm::backend::DrawClock;

    const PERIOD: Duration = Duration::from_micros(16_650);
    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn leaves_the_slowest_recent_draw_and_a_margin() {
        let mut clock = DrawClock::default();
        assert_eq!(clock.budget(PERIOD), MS(3), "never less than the 3 ms margin");
        clock.drew(MS(3));
        clock.drew(MS(1));
        // 3 ms decayed once (2.85 ms), plus the 3 ms margin
        assert_eq!(clock.budget(PERIOD), Duration::from_micros(5850));
        clock.drew(MS(30));
        assert_eq!(clock.budget(PERIOD), PERIOD / 2, "at most half a refresh");
    }

    #[test]
    fn misses_leave_more_until_ten_seconds_go_clean() {
        let mut clock = DrawClock::default();
        clock.drew(MS(2));
        let base = clock.budget(PERIOD);
        clock.shown(true);
        clock.shown(true);
        assert_eq!(clock.budget(PERIOD), base + MS(2));
        for _ in 0..599 {
            clock.shown(false);
        }
        assert_eq!(clock.budget(PERIOD), base + MS(2));
        clock.shown(false);
        assert_eq!(clock.budget(PERIOD), base + MS(1));
    }
}

mod session {
    use serde_json::json;
    use wm::session::{App, Entry, Place, parse};

    fn entry(command: &[&str], number: usize, column: usize) -> Entry {
        Entry {
            app: App { command: command.iter().map(|s| s.to_string()).collect(), cwd: "/home/me".into() },
            seat: 1,
            place: Place { screen: "BOE 0x0bca".into(), number, column, fullscreen: column == 1 },
        }
    }

    #[test]
    fn round_trip() {
        let entries = vec![entry(&["foot"], 2, 0), entry(&["brave", "--user-data-dir=/x y"], 0, 1)];
        let text = serde_json::Value::Array(entries.iter().map(Entry::to_json).collect()).to_string();
        assert_eq!(parse(&text), entries);
    }

    #[test]
    fn what_doesnt_read_is_left_out() {
        assert!(parse("").is_empty());
        assert!(parse("{}").is_empty());
        assert!(parse("[1, 2").is_empty());
        let good = entry(&["foot"], 1, 0).to_json();
        let text = json!([good, {"command": []}, {"command": ["x"], "seat": 0}, {"command": [1], "seat": 0, "screen": "s", "number": 1, "column": 0}]);
        assert_eq!(parse(&text.to_string()), vec![entry(&["foot"], 1, 0)]);
    }

    #[test]
    fn a_joined_command_line_is_split() {
        let owned = |c: &[&str]| c.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // Brave's rewritten /proc cmdline, and the session file it left.
        let joined = owned(&["/opt/brave-origin-bin/brave --force-device-scale-factor=0.9"]);
        let split = owned(&["/opt/brave-origin-bin/brave", "--force-device-scale-factor=0.9"]);
        assert_eq!(wm::session::unjoin(joined.clone()), split);
        let text = json!([{"command": joined, "cwd": "/", "seat": 0, "screen": "s", "number": 1, "column": 0}]);
        assert_eq!(parse(&text.to_string())[0].app.command, split);
        // Real argument lists, and a lone path with a space that exists, stay.
        assert_eq!(
            wm::session::unjoin(owned(&["brave", "--user-data-dir=/x y"])),
            owned(&["brave", "--user-data-dir=/x y"])
        );
        let dir = std::env::temp_dir().join("wm unjoin test");
        std::fs::create_dir_all(&dir).unwrap();
        let lone = vec![dir.to_string_lossy().into_owned()];
        assert_eq!(wm::session::unjoin(lone.clone()), lone);
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn a_process_command_line() {
        let app = App::of_pid(std::process::id()).unwrap();
        assert!(app.command[0].contains("unit"), "{:?}", app.command);
        assert_eq!(app.cwd, std::env::current_dir().unwrap());
        assert_eq!(App::of_pid(u32::MAX), None);
    }
}

mod seats {
    use wm::protocols::handlers::shares_seats;

    fn command(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| w.to_string()).collect()
    }

    /// The desktop portal's backends answer every seat's apps; nothing else does.
    #[test]
    fn only_the_portal_shares_seats() {
        assert!(shares_seats(&command(&["/usr/lib/xdg-desktop-portal-gtk"])));
        assert!(shares_seats(&command(&["/usr/lib/xdg-desktop-portal-gnome", "--replace"])));
        assert!(shares_seats(&command(&["xdg-desktop-portal-wlr"])));
        assert!(!shares_seats(&command(&["/usr/bin/zeditor", "xdg-desktop-portal-gtk"])));
        assert!(!shares_seats(&command(&["/opt/xdg-desktop-portal-gtk/bin/brave"])));
        assert!(!shares_seats(&[]));
    }
}

mod spawn {
    use wm::state::own_session;

    /// An app wm starts leads a session of its own (so its own CPU group),
    /// not wm's.
    #[test]
    fn own_session_leads_its_session() {
        let out = own_session(&mut std::process::Command::new("sh"))
            .args(["-c", "echo $$; ps -o sid= -p $$"])
            .output()
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        let mut lines = text.split_whitespace();
        let (pid, sid) = (lines.next().unwrap(), lines.next().unwrap());
        assert_eq!(pid, sid);
        let ours = std::fs::read_to_string("/proc/self/stat").unwrap();
        let our_sid = ours.rsplit(')').next().unwrap().split_whitespace().nth(3).unwrap().to_string();
        assert_ne!(sid, our_sid);
    }
}
