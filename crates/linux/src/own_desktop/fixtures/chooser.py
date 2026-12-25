"""A window whose button asks for a file in the dialog of GTK 3, and which then
shows the path in a label. `save` as the only argument makes it a dialog that
saves. It calls GTK by its C names, so it needs no binding."""

import sys
from ctypes import CDLL, CFUNCTYPE, c_char_p, c_int, c_void_p, cast

gtk, gobject = CDLL("libgtk-3.so.0"), CDLL("libgobject-2.0.so.0")
SAVES = sys.argv[1:] == ["save"]
YES, NO = -3, -6
kept = []


def widget(name, *args):
    make = getattr(gtk, name)
    make.restype = c_void_p
    return c_void_p(make(*args))


def when(of, signal, call, *types):
    called = CFUNCTYPE(None, c_void_p, *types, c_void_p)(call)
    kept.append(called)
    gobject.g_signal_connect_data(of, signal, called, None, None, 0)


def ask(_button, _data):
    yes = b"Save" if SAVES else b"Open"
    dialog = widget(
        "gtk_file_chooser_dialog_new", b"Pick a file", window, int(SAVES),
        b"Cancel", c_int(NO), yes, c_int(YES), None)
    gtk.gtk_dialog_set_default_response(dialog, YES)

    def answered(_dialog, answer, _data):
        if answer == YES:
            chosen = widget("gtk_file_chooser_get_filename", dialog)
            gtk.gtk_label_set_text(label, cast(chosen, c_char_p))
        gtk.gtk_widget_destroy(dialog)

    when(dialog, b"response", answered, c_int)
    gtk.gtk_widget_show_all(dialog)


gtk.gtk_init(None, None)
window = widget("gtk_window_new", 0)
gtk.gtk_window_set_title(window, b"Test page")
column = widget("gtk_box_new", 1, 4)
button = widget("gtk_button_new_with_label", b"Choose file")
label = widget("gtk_label_new", b"nothing yet")
gtk.gtk_container_add(window, column)
gtk.gtk_container_add(column, button)
gtk.gtk_container_add(column, label)
when(button, b"clicked", ask)
when(window, b"destroy", lambda *_: gtk.gtk_main_quit())
gtk.gtk_widget_show_all(window)
gtk.gtk_main()
