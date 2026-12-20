"""A bare X window laid over a rectangle of the screen, for the display
tests that ask what shows at a point.

usage: cover.py X Y WIDTH HEIGHT [override] [inputonly] [nopid] [pid=N] [mark] [title=T]

It makes a window of its own, with no toolkit, and says `up` once the
server has mapped it. It stays until its standard input ends.

    override    asks the window manager to leave it alone (a menu, a tooltip)
    inputonly   draws nothing and takes input
    nopid       sets no _NET_WM_PID
    pid=N       sets _NET_WM_PID to N, as a window of that process would
    mark        sets _OFFHAND_CONFIRM, the mark of offhand's own question
    title=T     the window's title (a managed window has one)
"""
import ctypes
import ctypes.util
import os
import sys

x11 = ctypes.CDLL(ctypes.util.find_library("X11"))
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
x11.XDefaultRootWindow.restype = ctypes.c_ulong
x11.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
x11.XInternAtom.restype = ctypes.c_ulong
x11.XInternAtom.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int]
x11.XCreateWindow.restype = ctypes.c_ulong
x11.XCreateWindow.argtypes = [
    ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_int, ctypes.c_uint,
    ctypes.c_uint, ctypes.c_uint, ctypes.c_int, ctypes.c_uint, ctypes.c_void_p,
    ctypes.c_ulong, ctypes.c_void_p,
]
x11.XChangeProperty.argtypes = [
    ctypes.c_void_p, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_ulong,
    ctypes.c_int, ctypes.c_int, ctypes.c_void_p, ctypes.c_int,
]
x11.XMapRaised.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
x11.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]


class Attributes(ctypes.Structure):
    _fields_ = [
        ("background_pixmap", ctypes.c_ulong), ("background_pixel", ctypes.c_ulong),
        ("border_pixmap", ctypes.c_ulong), ("border_pixel", ctypes.c_ulong),
        ("bit_gravity", ctypes.c_int), ("win_gravity", ctypes.c_int),
        ("backing_store", ctypes.c_int), ("backing_planes", ctypes.c_ulong),
        ("backing_pixel", ctypes.c_ulong), ("save_under", ctypes.c_int),
        ("event_mask", ctypes.c_long), ("do_not_propagate_mask", ctypes.c_long),
        ("override_redirect", ctypes.c_int), ("colormap", ctypes.c_ulong),
        ("cursor", ctypes.c_ulong),
    ]


x, y, width, height = (int(n) for n in sys.argv[1:5])
flags = sys.argv[5:]
display = x11.XOpenDisplay(None)
if not display:
    sys.exit("cover: no display")
root = x11.XDefaultRootWindow(display)
atom = lambda name: x11.XInternAtom(display, name.encode(), 0)  # noqa: E731
attributes = Attributes(override_redirect=1 if "override" in flags else 0, background_pixel=0xCC3333)
# CWBackPixel is 1 << 1 and CWOverrideRedirect 1 << 9; an input-only window takes no pixel.
inputonly = "inputonly" in flags
mask = (1 << 9) | (0 if inputonly else 1 << 1)
window = x11.XCreateWindow(
    display, root, x, y, width, height, 0, 0, 2 if inputonly else 1, 0, mask, ctypes.byref(attributes)
)


def cardinal(name, values):
    data = (ctypes.c_long * len(values))(*values)
    x11.XChangeProperty(display, window, atom(name), 6, 32, 0, data, len(values))


pids = [f for f in flags if f.startswith("pid=")]
if "nopid" not in flags:
    cardinal("_NET_WM_PID", [int(pids[0][4:]) if pids else os.getpid()])
if "mark" in flags:
    cardinal("_OFFHAND_CONFIRM", [window])
for flag in flags:
    if flag.startswith("title="):
        title = flag[6:].encode()
        x11.XChangeProperty(display, window, atom("_NET_WM_NAME"), atom("UTF8_STRING"), 8, 0, title, len(title))
        x11.XChangeProperty(display, window, atom("WM_NAME"), 31, 8, 0, title, len(title))
if "override" not in flags:
    # USPosition and USSize: the window manager puts it where it is asked.
    hints = (ctypes.c_long * 18)(3, x, y, width, height)
    x11.XChangeProperty(display, window, atom("WM_NORMAL_HINTS"), atom("WM_SIZE_HINTS"), 32, 0, hints, 18)
x11.XMapRaised(display, window)
x11.XSync(display, 0)
print("up", flush=True)
sys.stdin.read()
