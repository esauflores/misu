#!/usr/bin/env python3
"""The seat eval's fixture app: one small GTK 4 window per task (GTK 4 takes
every seat's input, so the agent's seat drives it), which writes what was
done to OUT/result.json, the eval's only source of truth.

    app.py TASK OUT
"""
import json
import os
import sys

TASK, OUT = sys.argv[1], sys.argv[2]
RESULT = os.path.join(OUT, "result.json")


def record(**data):
    """Merge DATA into the result file."""
    try:
        with open(RESULT) as f:
            now = json.load(f)
    except (OSError, ValueError):
        now = {}
    now.update(data)
    with open(RESULT, "w") as f:
        json.dump(now, f)


# Qt apps take every seat too, through their own toolkit: one Qt window.
if TASK == "qt-form":
    from PyQt6.QtWidgets import (QApplication, QCheckBox, QComboBox, QFormLayout, QLabel, QLineEdit,
                                 QPushButton, QWidget)
    qapp = QApplication([sys.argv[0]])
    qapp.setDesktopFileName("org.misu.SeatEval.qt_form")  # its Wayland app id
    w = QWidget()
    w.setWindowTitle("Weather settings")
    city, units, daily, status = QLineEdit(), QComboBox(), QCheckBox("Daily forecast"), QLabel("")
    units.addItems(["Metric", "Imperial"])
    city.setAccessibleName("City")
    units.setAccessibleName("Units")
    save = QPushButton("Save")
    save.clicked.connect(lambda: (record(city=city.text(), units=units.currentText(), daily=daily.isChecked()),
                                  status.setText("Saved.")))
    form = QFormLayout(w)
    form.addRow("City", city)
    form.addRow("Units", units)
    form.addRow(daily)
    form.addRow(save)
    form.addRow(status)
    w.resize(460, 300)
    w.show()
    sys.exit(qapp.exec())

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
from gi.repository import Gio, GLib, Gtk  # noqa: E402



def box(*children, vertical=True, spacing=8, margin=16):
    b = Gtk.Box(orientation=Gtk.Orientation.VERTICAL if vertical else Gtk.Orientation.HORIZONTAL, spacing=spacing)
    for m in ("top", "bottom", "start", "end"):
        getattr(b, f"set_margin_{m}")(margin)
    for c in children:
        b.append(c)
    return b


def labeled(text, widget):
    lab = Gtk.Label(label=text, xalign=0)
    lab.set_size_request(110, -1)
    lab.set_mnemonic_widget(widget)
    widget.set_hexpand(True)
    return box(lab, widget, vertical=False, margin=0)


def button(text, on_click):
    b = Gtk.Button(label=text)
    b.connect("clicked", lambda *_: on_click())
    return b


def form(win):
    name, email = Gtk.Entry(), Gtk.Entry()
    plan = Gtk.DropDown.new_from_strings(["Free", "Pro", "Team"])
    terms = Gtk.CheckButton(label="I accept the terms")
    status = Gtk.Label(label="")
    names = ["Free", "Pro", "Team"]

    def submit():
        record(name=name.get_text(), email=email.get_text(), plan=names[plan.get_selected()], terms=terms.get_active())
        status.set_label("Submitted.")

    win.set_title("Sign up")
    return box(Gtk.Label(label="Create your account", xalign=0), labeled("Name", name), labeled("Email", email),
               labeled("Plan", plan), terms, button("Submit", submit), status)


def read(win):
    win.set_title("Orders")
    record(opened=True)
    rows = [("#48190", "Nov 12", "Shipped", "$312.00"), ("#48213", "Nov 19", "Processing", "$1,284.50"),
            ("#48227", "Nov 21", "Shipped", "$76.25"), ("#48240", "Nov 24", "Cancelled", "$540.10")]
    grid = Gtk.Grid(column_spacing=24, row_spacing=6)
    for c, head in enumerate(("Order", "Date", "Status", "Total")):
        grid.attach(Gtk.Label(label=head, xalign=0, css_classes=["heading"]), c, 0, 1, 1)
    for r, row in enumerate(rows, 1):
        for c, cell in enumerate(row):
            grid.attach(Gtk.Label(label=cell, xalign=0), c, r, 1, 1)
    return box(Gtk.Label(label="Your recent orders", xalign=0), grid)


def listing(win):
    win.set_title("Groceries")
    items = ["Apples", "Bread", "Cheese", "Dates", "Eggs", "Flour", "Grapes", "Honey"]
    lb = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE)

    def refill():
        while (row := lb.get_row_at_index(0)) is not None:
            lb.remove(row)
        for it in items:
            lb.append(Gtk.Label(label=it, xalign=0, margin_top=4, margin_bottom=4, margin_start=8))

    def delete():
        row = lb.get_selected_row()
        if row is not None:
            items.pop(row.get_index())
            refill()

    refill()
    status = Gtk.Label(label="")

    def save():
        record(items=list(items))
        status.set_label("Saved.")

    return box(Gtk.Label(label="Shopping list", xalign=0), lb,
               box(button("Delete selected", delete), button("Save list", save), vertical=False, margin=0), status)


def slider(win):
    win.set_title("Sound")
    scale = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 0, 100, 1)
    scale.set_value(20)
    scale.set_draw_value(True)
    scale.set_size_request(320, -1)
    status = Gtk.Label(label="")

    def apply():
        record(volume=round(scale.get_value()))
        status.set_label("Applied.")

    return box(Gtk.Label(label="Output volume", xalign=0), scale, button("Apply", apply), status)


def save_dialog(win):
    win.set_title("Notes")
    view = Gtk.TextView(wrap_mode=Gtk.WrapMode.WORD)
    view.set_size_request(420, 160)

    def save():
        dialog = Gtk.FileDialog(title="Save note", initial_name="note.txt")

        def done(d, res):
            try:
                f = d.save_finish(res)
            except GLib.Error:
                return
            buf = view.get_buffer()
            text = buf.get_text(buf.get_start_iter(), buf.get_end_iter(), False)
            with open(f.get_path(), "w") as out:
                out.write(text)
            record(saved=f.get_path(), text=text)

        dialog.save(win, None, done)

    win.add_shortcut(Gtk.Shortcut.new(Gtk.ShortcutTrigger.parse_string("<Control>s"),
                                      Gtk.CallbackAction.new(lambda *_: (save(), True)[1])))
    return box(Gtk.Label(label="Write a note, then Save (Ctrl+S)", xalign=0), view, button("Save…", save))


def tabs(win):
    win.set_title("Preferences")
    nb = Gtk.Notebook()
    autosave = Gtk.CheckButton(label="Autosave every 5 minutes", active=True)
    nb.append_page(box(autosave, Gtk.CheckButton(label="Show line numbers")), Gtk.Label(label="General"))
    logging = Gtk.CheckButton(label="Enable debug logging")
    level = Gtk.DropDown.new_from_strings(["Errors", "Warnings", "Everything"])
    nb.append_page(box(logging, labeled("Log level", level)), Gtk.Label(label="Advanced"))
    status = Gtk.Label(label="")
    levels = ["Errors", "Warnings", "Everything"]

    def save():
        record(autosave=autosave.get_active(), logging=logging.get_active(), level=levels[level.get_selected()])
        status.set_label("Saved.")

    return box(nb, button("Save preferences", save), status)


def two_windows(win, app):
    win.set_title("Confirm device")
    entry = Gtk.Entry()
    status = Gtk.Label(label="")

    def confirm():
        record(code=entry.get_text())
        status.set_label("Confirmed.")

    other = Gtk.Window(application=app, title="Pairing code")
    other.set_default_size(320, 120)
    other.set_child(box(Gtk.Label(label="Enter this code on the other window:", xalign=0),
                        Gtk.Label(label="K7Q-29X", css_classes=["title-1"], selectable=True)))
    other.present()
    return box(Gtk.Label(label="Type the pairing code shown in the other window.", xalign=0),
               labeled("Code", entry), button("Confirm", confirm), status)


def scroll(win):
    win.set_title("Library")
    lb = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE)
    titles = [f"Report {n:02d}" for n in range(1, 61)]
    for t in titles:
        lb.append(Gtk.Label(label=t, xalign=0, margin_top=4, margin_bottom=4, margin_start=8))
    sw = Gtk.ScrolledWindow(vexpand=True)
    sw.set_child(lb)
    sw.set_size_request(320, 300)
    status = Gtk.Label(label="")

    def open_():
        row = lb.get_selected_row()
        if row is not None:
            record(opened=titles[row.get_index()])
            status.set_label(f"Opened {titles[row.get_index()]}.")

    return box(Gtk.Label(label="Pick a report", xalign=0), sw, button("Open", open_), status)


def menu(win):
    win.set_title("Report")
    status = Gtk.Label(label="")
    pop = Gtk.Popover()
    items = box(margin=4, spacing=2)
    for fmt in ("PDF", "CSV", "Spreadsheet"):
        def export(fmt=fmt):
            pop.popdown()
            record(exported=fmt)
            status.set_label(f"Exported as {fmt}.")
        b = Gtk.Button(label=f"Export as {fmt}", has_frame=False)
        b.connect("clicked", lambda *_, e=export: e())
        items.append(b)
    pop.set_child(items)
    more = Gtk.MenuButton(icon_name="open-menu-symbolic", popover=pop, tooltip_text="Main menu")
    more.update_property([Gtk.AccessibleProperty.LABEL], ["Main menu"])
    return box(box(Gtk.Label(label="Quarterly report", xalign=0, hexpand=True), more, vertical=False, margin=0),
               Gtk.Label(label="Revenue rose 12% over the quarter.", xalign=0), status)


def confirm(win):
    win.set_title("Account")
    status = Gtk.Label(label="")

    def ask():
        d = Gtk.AlertDialog(message="Delete the account?", detail="This can't be undone.", buttons=["Cancel", "Delete"],
                            cancel_button=0, default_button=0)

        def done(d, res):
            try:
                choice = d.choose_finish(res)
            except GLib.Error:
                return
            if choice == 1:
                record(deleted=True)
                status.set_label("Account deleted.")
        d.choose(win, None, done)
    return box(Gtk.Label(label="Signed in as ada@example.com", xalign=0), button("Delete account…", ask), status)


def order(win):
    win.set_title("Order")
    qty = Gtk.SpinButton.new_with_range(1, 99, 1)
    first = None
    ships = []
    for name in ("Standard", "Express", "Overnight"):
        r = Gtk.CheckButton(label=name, group=first)
        first = first or r
        ships.append(r)
    ships[0].set_active(True)
    status = Gtk.Label(label="")

    def place():
        qty.update()
        record(quantity=qty.get_value_as_int(), shipping=next(r.get_label() for r in ships if r.get_active()))
        status.set_label("Order placed.")
    return box(Gtk.Label(label="Blue mug, $12 each", xalign=0), labeled("Quantity", qty),
               Gtk.Label(label="Shipping", xalign=0), *ships, button("Place order", place), status)


def search(win):
    win.set_title("Contacts")
    first = ["Ada", "Ben", "Cleo", "Dev", "Eli", "Fay", "Gus", "Hana", "Ivo", "Jun", "Kai", "Lena", "Milo", "Nia",
             "Omar", "Pia", "Quin", "Rosa", "Sami", "Tess", "Uma", "Vic", "Wren", "Xia", "Yara", "Zoe"]
    last = ["Abbott", "Brooks", "Chen", "Diaz", "Evans", "Fox", "Gray", "Hale", "Quint"]
    names = sorted(f"{f} {l}" for f in first for l in last)
    entry = Gtk.SearchEntry(placeholder_text="Search contacts")
    entry.update_property([Gtk.AccessibleProperty.LABEL], ["Search contacts"])
    lb = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE)
    for n in names:
        lb.append(Gtk.Label(label=n, xalign=0, margin_top=4, margin_bottom=4, margin_start=8))
    lb.set_filter_func(lambda row: entry.get_text().lower() in names[row.get_index()].lower())
    entry.connect("search-changed", lambda *_: lb.invalidate_filter())
    sw = Gtk.ScrolledWindow(vexpand=True)
    sw.set_child(lb)
    sw.set_size_request(320, 300)
    status = Gtk.Label(label="")

    def open_():
        row = lb.get_selected_row()
        if row is not None:
            record(opened=names[row.get_index()])
            status.set_label(f"Opened {names[row.get_index()]}.")
    return box(entry, sw, button("Open", open_), status)


BUILD = {"menu": menu, "confirm": confirm, "order": order, "search": search, "form": form, "read": read, "list": listing, "slider": slider, "save-dialog": save_dialog,
         "tabs": tabs, "two-windows": two_windows, "scroll": scroll}


def activate(app):
    win = Gtk.ApplicationWindow(application=app)
    win.set_default_size(460, 360)
    build = BUILD[TASK]
    win.set_child(build(win, app) if TASK == "two-windows" else build(win))
    win.present()


app = Gtk.Application(application_id=f"org.misu.SeatEval.{TASK.replace('-', '_')}", flags=Gio.ApplicationFlags.NON_UNIQUE)
app.connect("activate", activate)
app.run([sys.argv[0]])
