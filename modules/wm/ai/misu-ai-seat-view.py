"""misu-ai-seat view [WINDOW_ID]: a window on the agent's seat as text, from
its accessibility tree (AT-SPI), in place of a screenshot: each control with
its role, name, state or value and the screen point to click, and the text
it shows. Run by misu-ai-seat; WINDOW_ID defaults to seat 1's focus.

AT-SPI gives positions within the window on Wayland; wm gives the window's,
so a control's point is the two added. Apps not on the accessibility bus
(X11 ones, most Electron, Zed) have no tree: take a shot.
"""
import json
import subprocess
import sys

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402

# The roles an agent acts on: one line each, with the point to click.
CONTROLS = {
    "button", "push button", "toggle button", "check box", "radio button", "text", "entry", "password text",
    "combo box", "slider", "spin button", "menu item", "check menu item", "radio menu item",
    "page tab", "list item", "tree item", "table cell", "link", "menu", "switch", "scroll bar",
}
S = Atspi.StateType


def seat_tree():
    out = subprocess.run(["wm", "msg", "seat", "1", "tree"], capture_output=True, text=True, check=True).stdout
    return json.loads(out)["result"]


def target_window(tree, wanted):
    seat = next(s for s in tree["seats"] if s["id"] == 1)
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


def match(win):
    """The window's frame: the same title, the active one among several."""
    same = [f for f in frames() if (f.get_name() or "") == win["title"]]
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


def describe(f, win):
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
            named.update(under)
            named.add(name)
            # a list item's or tab's children may be controls of their own;
            # anything else's are its label
            if role == "combo box" and st.contains(S.EXPANDED):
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

    walk(f, 0, (0, 0, win["width"], win["height"]))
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


def main():
    tree = seat_tree()
    # misu-ai-seat list: the windows on its workspace, one line each (the
    # user's own aren't its business)
    if sys.argv[1:] == ["--list"]:
        seat = next(s for s in tree["seats"] if s["id"] == 1)
        wins = [w for ws in tree["workspaces"] if ws["id"] == seat["workspace"] for w in ws["windows"]]
        print("\n".join(window_line(w) for w in wins) or "no windows on your workspace")
        return
    win, wins = target_window(tree, sys.argv[1] if len(sys.argv) > 1 else None)
    head = f'window {win["id"]}: {win["app_id"]} "{win["title"]}" at {round(win["x"])},{round(win["y"])} {round(win["width"])}x{round(win["height"])}'
    others = [f'{w["id"]} "{w["title"]}"' for w in wins if w["id"] != win["id"]]
    f = match(win)
    if f is None:
        print(head)
        print("  no accessibility tree for it (X11, Electron or Zed): take a shot")
    else:
        print(head)
        print("\n".join(describe(f, win)) or "  (nothing showing)")
    if others:
        print(f"other windows on your workspace: {', '.join(others)} (view ID, focus ID)")
    # A dialog the action opened (Save, Open, a confirm) takes the focus:
    # show it here too, so it needs no list and view of its own.
    focused = next((w for w in wins if w["activated"] and w["id"] != win["id"]), None)
    if focused is not None:
        g = match(focused)
        if g is not None:
            print()
            print(window_line(focused))
            print("\n".join(describe(g, focused)) or "  (nothing showing)")


main()
