"""A GTK 3 stand-in app for the display tests of `offhand mcp`.

usage: standin.py TITLE STATE_FILE

One window: a text field, a check box, and the buttons "Press", "Delete"
and "Wait". After every change it rewrites STATE_FILE with what the app
holds, so a test reads the app's own word and not offhand's.
"""
import json
import os
import sys

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk  # noqa: E402

title, path = sys.argv[1], sys.argv[2]
state = {"press": 0, "delete": 0, "text": "", "checked": False, "size": [0, 0]}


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


window.connect("size-allocate", sized)
window.connect("destroy", Gtk.main_quit)
window.show_all()
save()
Gtk.main()
