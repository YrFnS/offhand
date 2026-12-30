"""A GTK 3 window whose one button writes down what it sees of the pointer.

usage: presses.py TITLE FILE

A line in FILE for each press and each release that reaches the button
"Twice": what it is, and the X server's time of it in milliseconds. The
second press of what GTK takes for a double click is followed by a line
`double` with the same time. The first line is `limit` and the longest time
GTK lets pass between the two presses of a double click.
"""
import sys

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gdk, Gtk  # noqa: E402

title, path = sys.argv[1], sys.argv[2]
NAMES = {
    Gdk.EventType.BUTTON_PRESS: "press",
    Gdk.EventType.DOUBLE_BUTTON_PRESS: "double",
    Gdk.EventType.BUTTON_RELEASE: "release",
}


def note(what, time):
    with open(path, "a", encoding="utf-8") as out:
        out.write("%s %d\n" % (what, time))


def seen(_button, event):
    if event.type in NAMES:
        note(NAMES[event.type], event.time)
    return False


window = Gtk.Window(title=title)
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
box.add(Gtk.Label(label="Presses of the button are written down"))
button = Gtk.Button(label="Twice")
button.connect("button-press-event", seen)
button.connect("button-release-event", seen)
box.add(button)
window.add(box)
window.connect("destroy", Gtk.main_quit)
window.show_all()
note("limit", Gtk.Settings.get_default().props.gtk_double_click_time)
Gtk.main()
