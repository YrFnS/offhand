"""A GTK 3 stand-in app for the display tests of `offhand mcp`.

usage: standin.py TITLE STATE_FILE [rows [SECRET]]

One window: a text field, a check box, and the buttons "Press", "Delete"
and "Wait". After every change it rewrites STATE_FILE with what the app
holds, so a test reads the app's own word and not offhand's.

With a third argument, `rows`, it adds a password field "Secret" (the state
holds its text length, `secret`, and never its text), a button "Lock" that
only counts, and `keys`: the name of every key press that reaches the
window, such as "ctrl+q" or "a". SECRET, a fourth argument, is what the
password field starts with. The state always holds the app's `pid`.
"""
import json
import os
import sys

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk  # noqa: E402

title, path = sys.argv[1], sys.argv[2]
state = {"press": 0, "delete": 0, "text": "", "checked": False, "size": [0, 0], "pid": os.getpid()}


def save(*_):
    with open(path + ".tmp", "w", encoding="utf-8") as out:
        json.dump(state, out)
    os.replace(path + ".tmp", path)


def named(widget, name):
    widget.get_accessible().set_name(name)
    return widget


def count(key):
    def pressed(_button):
        state[key] += 1
        save()

    return pressed


window = Gtk.Window(title=title)
window.set_default_size(320, 240)
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
window.add(box)

field = named(Gtk.Entry(), "Notes")
field.connect("changed", lambda e: (state.update(text=e.get_text()), save()))
box.add(field)

check = named(Gtk.CheckButton(label="Agree"), "Agree")
check.connect("toggled", lambda c: (state.update(checked=c.get_active()), save()))
box.add(check)

for label, key in (("Press", "press"), ("Delete", "delete")):
    button = Gtk.Button(label=label)
    button.connect("clicked", count(key))
    box.add(button)


def sized(_widget, allocation):
    state["size"] = [allocation.width, allocation.height]
    save()


if len(sys.argv) > 3 and sys.argv[3] == "rows":
    from gi.repository import Gdk  # noqa: E402

    state.update(secret=0, lock=0, keys=[])
    secret = named(Gtk.Entry(), "Secret")
    secret.set_visibility(False)
    secret.set_text(sys.argv[4] if len(sys.argv) > 4 else "")
    state["secret"] = len(secret.get_text())
    secret.connect("changed", lambda e: (state.update(secret=len(e.get_text())), save()))
    box.add(secret)
    lock = Gtk.Button(label="Lock")
    lock.connect("clicked", count("lock"))
    box.add(lock)

    def keyed(_window, event):
        name = Gdk.keyval_name(event.keyval) or "?"
        if event.state & Gdk.ModifierType.CONTROL_MASK:
            name = "ctrl+" + name
        state["keys"].append(name)
        save()
        return False

    window.connect("key-press-event", keyed)

window.connect("size-allocate", sized)
window.connect("destroy", Gtk.main_quit)
window.show_all()
save()
Gtk.main()
