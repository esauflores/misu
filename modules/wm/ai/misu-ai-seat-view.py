"""misu-ai-seat view [WINDOW_ID]: a window on the agent's seat as text, from
its accessibility tree (AT-SPI), in place of a screenshot: each control with
its role, name, state or value and the screen point to click, and the text
it shows. Run by misu-ai-seat; WINDOW_ID defaults to the seat's focus
(MISU_AI_SEAT, else seat 1).

--act CMD ARGS: misu-ai-seat's actions (click, double-click, fill, type, key,
scroll). A click takes a point or a control's label, found in the focused
window (and a dialog over it) as it is then. After the action, the lines of
the view that changed are printed, not the whole view: each turn re-sends
what came before, so a full view after every action costs the most.

AT-SPI gives positions within the window on Wayland; wm gives the window's,
so a control's point is the two added. Apps not on the accessibility bus
(X11 ones, most Electron, Zed) have no tree: take a shot.
"""
import json
import os
import subprocess
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402

SEAT = os.environ.get("MISU_AI_SEAT", "1")

# The roles an agent acts on: one line each, with the point to click.
CONTROLS = {
    "button", "push button", "toggle button", "check box", "radio button", "text", "entry", "password text",
    "combo box", "slider", "spin button", "menu item", "check menu item", "radio menu item",
    "page tab", "list item", "tree item", "table cell", "link", "menu", "switch", "scroll bar",
}
S = Atspi.StateType


def seat_tree():
    out = subprocess.run(["wm", "msg", "seat", SEAT, "tree"], capture_output=True, text=True, check=True).stdout
    return json.loads(out)["result"]


def target_window(tree, wanted):
    seat = next(s for s in tree["seats"] if s["id"] == int(SEAT))
    wins = [w for ws in tree["workspaces"] if ws["id"] == seat["workspace"] for w in ws["windows"]]
    wid = int(wanted) if wanted else seat.get("focus")
    win = next((w for w in wins if w["id"] == wid), None)
    if win is None:
        sys.exit(f"misu-ai-seat view: no window {wid} on your workspace (misu-ai-seat list)")
    return win, wins


def frames():
    """Every top-level window on the accessibility bus, with its app."""
    desk = Atspi.get_desktop(0)
    for i in range(desk.get_child_count()):
        app = desk.get_child_at_index(i)
        if app is None:
            continue
        for j in range(app.get_child_count()):
            f = app.get_child_at_index(j)
            if f is not None:
                yield f


def pid_of(f):
    try:
        return f.get_process_id()
    except Exception:
        return None


def match(win):
    """The window's frame: the same title, in the same process when wm knows
    it (another seat may show a window with the same title), the active one
    among several."""
    same = [f for f in frames() if (f.get_name() or "") == win["title"]]
    own = [f for f in same if win.get("pid") and pid_of(f) == win["pid"]]
    same = own or same
    if not same:
        return None
    return next((f for f in same if f.get_state_set().contains(S.ACTIVE)), same[0])


def text_of(a):
    try:
        t = a.get_text_iface() if hasattr(a, "get_text_iface") else None
    except Exception:
        t = None
    try:
        n = Atspi.Text.get_character_count(a)
        return Atspi.Text.get_text(a, 0, n) if n else ""
    except Exception:
        return ""


def value_of(a):
    try:
        v = Atspi.Value.get_current_value(a)
        lo, hi = Atspi.Value.get_minimum_value(a), Atspi.Value.get_maximum_value(a)
        return f"{v:g} (from {lo:g} to {hi:g})"
    except Exception:
        return None


def labels_under(a, depth=0):
    """The text a control shows (a combo box's current choice, a row's label)."""
    if depth > 8:
        return []
    out = []
    for i in range(a.get_child_count()):
        c = a.get_child_at_index(i)
        if c is None:
            continue
        if c.get_role_name() == "label" and c.get_name():
            out.append(c.get_name())
        out += labels_under(c, depth + 1)
    return out


def describe(f, win, controls=None):
    lines, named = [], set()

    def walk(a, depth, clip, off=(0, 0), parent=None):
        if depth > 40:
            return
        st = a.get_state_set()
        if not st.contains(S.SHOWING):
            return
        try:
            e = a.get_extents(Atspi.CoordType.WINDOW)
        except Exception:
            e = None
        role, name = a.get_role_name(), (a.get_name() or "").strip()
        seen = True
        if e is not None:
            if e.width <= 0 or e.height <= 0:
                return
            x, y, w, h = e.x + off[0], e.y + off[1], e.width, e.height
            # A child no bigger than its parent lies inside it: GTK counts a
            # box's margin twice inside a notebook page, so one sticking out
            # goes back in, with everything under it.
            if parent is not None and w <= parent[2] and h <= parent[3]:
                dx = (parent[0] + parent[2]) - (x + w) if x + w > parent[0] + parent[2] else max(0, parent[0] - x)
                dy = (parent[1] + parent[3]) - (y + h) if y + h > parent[1] + parent[3] else max(0, parent[1] - y)
                if dx or dy:
                    off, x, y = (off[0] + dx, off[1] + dy), x + dx, y + dy
            parent = (x, y, w, h)
            # nothing of it in its pane (or the window): scrolled away
            if x >= clip[2] or y >= clip[3] or x + w <= clip[0] or y + h <= clip[1]:
                return
            cx, cy = x + w / 2, y + h / 2
            # a control or text counts as showing when its middle does
            seen = clip[0] <= cx < clip[2] and clip[1] <= cy < clip[3]
            if role in ("scroll pane", "viewport"):
                clip = (max(clip[0], x), max(clip[1], y), min(clip[2], x + w), min(clip[3], y + h))
        if role in CONTROLS and e is not None and seen:
            kids = [a.get_child_at_index(i) for i in range(a.get_child_count())]
            # a drop-down shows its choice on its button; its open list is below
            button = next((c for c in kids if c is not None and c.get_role_name() == "toggle button"), None) if role == "combo box" else None
            under = list(dict.fromkeys(labels_under(button if button is not None else a)))
            if role == "table cell" and not (name or under):
                return
            shows = " · ".join(under)
            label = name or shows
            v = value_of(a) if role in ("slider", "scroll bar", "spin button") else None
            parts = [role]
            if label and not (v and label == v.split(" ")[0]):
                parts.append(json.dumps(label, ensure_ascii=False))
            if role in ("text", "entry", "spin button"):
                parts.append("= " + json.dumps(text_of(a), ensure_ascii=False))
            elif role == "combo box" and shows and shows != label:
                parts.append("= " + json.dumps(shows, ensure_ascii=False))
            if v:
                parts.append(f"= {v}")
            flags = [n for n, s in (("checked", S.CHECKED), ("selected", S.SELECTED), ("focused", S.FOCUSED),
                                    ("expanded", S.EXPANDED)) if st.contains(s)]
            if role in ("check box", "toggle button", "switch", "radio button") and not st.contains(S.CHECKED):
                flags.append("not checked")
            if not st.contains(S.SENSITIVE):
                flags.append("disabled")
            if flags:
                parts.append(f"({', '.join(flags)})")
            parts.append(f"at {round(win['x'] + cx)} {round(win['y'] + cy)}")
            lines.append((cy, cx, " ".join(parts), False))
            if controls is not None:
                controls.append({"role": role, "label": "" if v and label == v.split(" ")[0] else label, "shows": shows, "line": " ".join(parts), "obj": a,
                                 "x": round(win["x"] + cx), "y": round(win["y"] + cy), "cx": cx, "cy": cy, "top": y,
                                 "checked": st.contains(S.CHECKED)})
            named.update(under)
            named.add(name)
            # a list item's or tab's children may be controls of their own;
            # anything else's are its label
            # An open drop-down's list, or a menu button's popover, is under it.
            if st.contains(S.EXPANDED):
                for c in kids:
                    if c is not None and c is not button and c.get_role_name() != "toggle button":
                        walk(c, depth + 1, clip, off, parent)
                return
            if role not in ("list item", "page tab", "tree item", "menu"):
                return
        elif role in ("label", "static", "heading", "paragraph") and name and e is not None and seen:
            lines.append((cy, cx, name, True))
        for i in range(a.get_child_count()):
            c = a.get_child_at_index(i)
            if c is not None:
                walk(c, depth + 1, clip, off, parent)

    # A window that draws its own shadow (GTK 3: the portal's file chooser)
    # is bigger on the bus than in wm by the shadow's margins: AT-SPI counts
    # from the shadow's corner, wm from the window's.
    try:
        fe = f.get_extents(Atspi.CoordType.WINDOW)
        margin = (max(0, (fe.width - win["width"]) // 2), max(0, (fe.height - win["height"]) // 2))
    except Exception:
        margin = (0, 0)
    walk(f, 0, (0, 0, win["width"], win["height"]), (-margin[0], -margin[1]))
    # A control with no name of its own (a slider, a field) goes by the text
    # beside it on its left, else the nearest text just above it.
    # A named one also goes by the text left of it ("Units" for a Qt combo
    # box that is named after its choice).
    texts = [(cy, cx, t) for cy, cx, t, is_text in lines if is_text]
    bare = [c for c in controls or [] if not c["label"]]
    for cy, cx, text in texts:
        # a text names only the first control right of it
        right = [c for c in controls or [] if abs(c["cy"] - cy) <= 6 and c["cx"] > cx]
        if right:
            c = min(right, key=lambda c: c["cx"])
            if not c["label"]:
                c["label"] = text
            else:
                c["near"] = text
    for c in bare:
        above = [t for t in texts if 0 < c["top"] - t[0] <= 40]
        if not c["label"] and above:
            c["label"] = max(above, key=lambda t: t[0])[2]
    # In reading order, a row of text (a table's) on one line; text that only
    # repeats a control's name (its label beside it) or the title left out.
    out, row, row_y = [], [], None
    def flush():
        if row:
            out.append("  " + " · ".join(json.dumps(t, ensure_ascii=False) for t in row))
            row.clear()
    for cy, cx, text, is_text in sorted(lines, key=lambda l: (round(l[0] / 6), l[1])):
        if is_text and text in named | {win["title"]}:
            continue
        if not is_text or row_y is None or abs(cy - row_y) > 6:
            flush()
        if is_text:
            row.append(text)
            row_y = cy
        else:
            out.append("  " + text)
            row_y = None
    flush()
    return out


def window_line(w):
    return (f'window {w["id"]}: {w["app_id"]} "{w["title"]}" at {round(w["x"])},{round(w["y"])} '
            f'{round(w["width"])}x{round(w["height"])}{" (focused)" if w["activated"] else ""}')


def snapshot(tree, wanted=None):
    """The view's lines (the focused dialog's after the window's) and the
    controls in them, the dialog's first: it is on top."""
    win, wins = target_window(tree, wanted)
    head = f'window {win["id"]}: {win["app_id"]} "{win["title"]}" at {round(win["x"])},{round(win["y"])} {round(win["width"])}x{round(win["height"])}'
    others = [f'{w["id"]} "{w["title"]}"' for w in wins if w["id"] != win["id"]]
    lines, controls, top = [head], [], []
    f = match(win)
    if f is None:
        lines.append("  no accessibility tree for it (X11, Electron or Zed): take a shot")
    else:
        lines += describe(f, win, controls) or ["  (nothing showing)"]
    if others:
        lines.append(f"other windows on your workspace: {', '.join(others)} (view ID, focus ID)")
    # A dialog the action opened (Save, Open, a confirm) takes the focus:
    # show it here too, so it needs no list and view of its own.
    focused = next((w for w in wins if w["activated"] and w["id"] != win["id"]), None)
    if focused is not None:
        g = match(focused)
        if g is not None:
            lines += ["", window_line(focused)] + (describe(g, focused, top) or ["  (nothing showing)"])
    return win, lines, top + controls


SAVED = os.path.join(os.environ.get("XDG_RUNTIME_DIR", "/tmp"), "misu-ai-seat-view.json")


def save(win, lines):
    try:
        with open(SAVED, "w") as fh:
            json.dump({"window": win["id"], "lines": lines}, fh)
    except OSError:
        pass


def saved():
    try:
        with open(SAVED) as fh:
            return json.load(fh)
    except (OSError, ValueError):
        return {}


def wm(*args):
    r = subprocess.run(["wm", "msg", "seat", SEAT, *map(str, args)], capture_output=True, text=True)
    out = (r.stdout or r.stderr).strip()
    try:
        err = json.loads(out).get("error")
    except ValueError:
        err = out or None
    if r.returncode or err:
        sys.exit(f"misu-ai-seat: {err or out}")


def norm(s):
    return " ".join(str(s or "").lower().split())


def find(controls, label, roles=None, scrolled=None):
    """The one control named LABEL: its exact name first, then a part of it.
    Not there, but a list is: the list scrolls (down, then up) until a row
    of that name shows; SCROLLED gets the controls then."""
    pool = [c for c in controls if roles is None or c["role"] in roles]
    want = norm(label)
    word = lambda c: f" {want} " in f" {norm(c['label'])} "
    for fits in (lambda c: norm(c["label"]) == want, lambda c: norm(c.get("near")) == want,
                 lambda c: norm(c["label"]).startswith(want + " "), word, lambda c: want in norm(c["label"])):
        found = [c for c in pool if fits(c)]
        if len(found) == 1:
            return found[0]
        if found:
            raise LookupError(f'misu-ai-seat: several controls fit "{label}": '
                              + "; ".join(c["line"] for c in found[:8]) + ". Click the one you mean by its point")
    # a role's name, when one control has it (fill text …, fill slider 70)
    same = [c for c in pool if c["role"] == want]
    if len(same) == 1:
        return same[0]
    rows = [c for c in pool if c["role"] in ("list item", "tree item", "table cell")]
    if scrolled is not None and rows:
        x, y = rows[0]["x"], (rows[0]["y"] + rows[-1]["y"]) // 2
        for dy in (5,) * 20 + (-5,) * 40:
            before = [c["line"] for c in rows]
            wm("scroll", 0, dy, x, y)
            time.sleep(0.15)
            _, _, now = snapshot(seat_tree())
            rows = [c for c in now if c["role"] in ("list item", "tree item", "table cell")]
            hit = [c for c in rows if norm(c["label"]) == want or norm(c["label"]).startswith(want + " ")]
            if len(hit) == 1:
                scrolled[:] = now
                return hit[0]
            if [c["line"] for c in rows] == before and dy > 0:
                continue  # at the bottom: the ups come next
            if [c["line"] for c in rows] == before:
                break  # at the top too
    raise LookupError(f'misu-ai-seat: no control "{label}" in the window now. Run view, or click by point')


def locate(label, scrolled=None):
    """The control named LABEL in the focused window, else in the one other
    window on the workspace that has it, which then takes the focus (a code
    read in one window, typed into another)."""
    tree = seat_tree()
    win, lines, controls = snapshot(tree)
    try:
        return win, lines, find(controls, label, scrolled=scrolled)
    except LookupError as e:
        first = e
    if "several" in str(first):
        sys.exit(str(first))
    _, wins = target_window(tree, None)
    hits = []
    for w in wins:
        if w["id"] == win["id"]:
            continue
        f = match(w)
        found = []
        if f is not None:
            describe(f, w, found)
        try:
            hits.append((w, find(found, label)))
        except LookupError:
            pass
    if len(hits) != 1:
        sys.exit(str(first))
    w, _ = hits[0]
    subprocess.run(["wm", "msg", "seat", SEAT, "focus-window", str(w["id"])], capture_output=True)
    time.sleep(0.2)
    win, lines, controls = snapshot(seat_tree())
    try:
        return win, lines, find(controls, label)
    except LookupError as e:
        sys.exit(str(e))


def settle(before):
    """The view once the app has answered: again after a moment if nothing
    changed yet (AT-SPI follows the app a little late)."""
    for wait in (0.15, 0.35, 0.5):
        time.sleep(wait)
        win, lines, controls = snapshot(seat_tree())
        if lines != before:
            break
    return win, lines, controls


def report(said, before, before_win):
    win, lines, _ = settle(before)
    save(win, lines)
    if before_win != win["id"] or not before:
        print("\n".join([said, "the view now:"] + lines))
        return
    had, has = set(before), set(lines)
    added = [l for l in lines[1:] if l not in had and l.strip()]
    # A control that changed keeps its point: its new line is enough.
    at = lambda l: l.rsplit(" at ", 1)[-1] if " at " in l else None
    moved = {at(l) for l in added} - {None}
    gone = [l for l in before[1:] if l not in has and l.strip() and at(l) not in moved]
    if not added and not gone:
        print(f"{said}; the window shows no change")
        return
    out = [said] + (["now:"] + added if added else []) + (["gone:"] + gone if gone else [])
    print("\n".join(out))


def act(cmd, args):
    last = saved()
    before, before_win = last.get("lines"), last.get("window")
    point = len(args) == 2 and all(a.lstrip("-").isdigit() for a in args)
    if cmd in ("click", "double-click"):
        if not args:
            sys.exit(f"usage: misu-ai-seat {cmd} X Y | LABEL")
        if point:
            wm(cmd, *args)
            return report("ok", before, before_win)
        win, lines, c = locate(" ".join(args), scrolled=[])
        wm(cmd, c["x"], c["y"])
        return report(f'clicked {c["line"]}', lines, win["id"])
    if cmd == "fill":
        if len(args) != 2:
            sys.exit("usage: misu-ai-seat fill LABEL VALUE (each quoted)")
        label, value = args
        win, lines, c = locate(label)
        role = c["role"]
        if role in ("text", "entry", "password text", "spin button"):
            wm("click", c["x"], c["y"])
            wm("key", "ctrl+a")
            if value:
                wm("type", value)
            else:
                wm("key", "BackSpace")
        elif role in ("check box", "switch", "toggle button", "radio button"):
            want = norm(value) in ("true", "on", "yes", "1", "checked")
            if c["checked"] != want:
                wm("click", c["x"], c["y"])
        elif role in ("slider", "scroll bar"):
            try:
                target = float(value)
                Atspi.Value.set_current_value(c["obj"], target)
                ok = abs(Atspi.Value.get_current_value(c["obj"]) - target) < 1e-6
            except Exception:
                ok = False
            if not ok:
                sys.exit(f"misu-ai-seat: {c['line']} takes no value through AT-SPI: click it, then key Right or Left")
        elif role == "combo box":
            if norm(c["shows"]) != norm(value):
                wm("click", c["x"], c["y"])
                time.sleep(0.3)
                _, _, opened = snapshot(seat_tree())
                try:
                    choice = find(opened, value, ("list item", "menu item", "radio menu item", "check menu item"))
                except LookupError as e:
                    sys.exit(str(e))
                wm("click", choice["x"], choice["y"])
        else:
            sys.exit(f"misu-ai-seat: fill takes a text field, check box, slider or drop-down, not {c['line']}: click it")
        return report(f'filled {role} "{c["label"]}"', lines, win["id"])
    if cmd == "type":
        wm("type", " ".join(args))
    elif cmd == "key":
        if not args:
            sys.exit("usage: misu-ai-seat key COMBO [N]")
        times = int(args[1]) if len(args) > 1 and args[1].isdigit() else 1
        for _ in range(times):
            wm("key", args[0])
    elif cmd == "scroll":
        wm("scroll", *args)
    else:
        sys.exit(f"misu-ai-seat: no action {cmd}")
    report("ok", before, before_win)


def main():
    if sys.argv[1:2] == ["--act"]:
        return act(sys.argv[2], sys.argv[3:])
    tree = seat_tree()
    # misu-ai-seat list: the windows on its workspace, one line each (the
    # user's own aren't its business)
    if sys.argv[1:] == ["--list"]:
        seat = next(s for s in tree["seats"] if s["id"] == int(SEAT))
        wins = [w for ws in tree["workspaces"] if ws["id"] == seat["workspace"] for w in ws["windows"]]
        print("\n".join(window_line(w) for w in wins) or "no windows on your workspace")
        return
    win, lines, _ = snapshot(tree, sys.argv[1] if len(sys.argv) > 1 else None)
    # The focused window's view is what the next action's changes are against.
    if len(sys.argv) == 1 or win.get("activated"):
        save(win, lines)
    print("\n".join(lines))


main()
