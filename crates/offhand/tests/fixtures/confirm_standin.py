"""A GTK 3 stand-in app for the display test of the confirmation dialog.

usage: confirm_standin.py TITLE STATE_FILE

One window with one button, "Delete". After every change it rewrites
STATE_FILE with what the app holds: how many times the button was pressed,
whether the window has the keyboard now, and how many times it lost it, so
that a test reads the app's own word and not offhand's.
"""
import json
import os
import sys

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk  # noqa: E402

title, path = sys.argv[1], sys.argv[2]
state = {"delete": 0, "focus": False, "focus_lost": 0}


def save():
    with open(path + ".tmp", "w", encoding="utf-8") as out:
        json.dump(state, out)
    os.replace(path + ".tmp", path)


def pressed(_button):
    state["delete"] += 1
    save()


def focus_changed(window, _spec):
    had = state["focus"]
    state["focus"] = window.has_toplevel_focus()
    if had and not state["focus"]:
        state["focus_lost"] += 1
    save()


window = Gtk.Window(title=title)
window.set_default_size(320, 200)
button = Gtk.Button(label="Delete")
button.connect("clicked", pressed)
window.add(button)
window.connect("notify::has-toplevel-focus", focus_changed)
window.connect("destroy", Gtk.main_quit)
window.show_all()
save()
Gtk.main()
