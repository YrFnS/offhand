# A GTK 3 stand-in for the pointer test of `linux_pointer.rs`: one window
# with two buttons side by side that fill it, and a log of the pointer positions the
# window saw. Usage: pointer_window.py LOG
import sys

import gi

gi.require_version("Gdk", "3.0")
gi.require_version("Gtk", "3.0")
from gi.repository import Gdk, Gtk

log = open(sys.argv[1], "a", buffering=1)


def moved(_widget, event):
    log.write("%d %d\n" % (event.x_root, event.y_root))
    return False


window = Gtk.Window(title="Offhand pointer stand-in")
window.set_default_size(400, 300)
row = Gtk.Box(homogeneous=True)
buttons = [Gtk.Button(label="Left"), Gtk.Button(label="Right")]
for widget in [window, *buttons]:
    widget.add_events(Gdk.EventMask.POINTER_MOTION_MASK)
    widget.connect("motion-notify-event", moved)
    # A move across the edge of a widget arrives as an enter, not a motion.
    widget.connect("enter-notify-event", moved)
for button in buttons:
    row.pack_start(button, True, True, 0)
window.add(row)
window.connect("destroy", Gtk.main_quit)
window.show_all()
Gtk.main()
