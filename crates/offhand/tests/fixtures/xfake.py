"""A second X client that posts input, for the display tests of `offhand mcp`.

usage: xfake.py tap KEYSYM HOLD_MILLIS [TIMES] | move X Y | hold

`tap` presses a key, holds it for HOLD_MILLIS and lets it go, TIMES times
(1 by default), with HOLD_MILLIS of rest between two taps; `move` puts the
pointer at X, Y of the screen. `hold` keeps the connection open, and
says `up`, until its standard input ends: an X server given no client for
a moment resets, and drops a client that connects during the reset. Both go through XTEST, as a person's own
device does not, but as any other program's input does.
"""
import ctypes
import ctypes.util
import sys
import time

x11 = ctypes.CDLL(ctypes.util.find_library("X11"))
xtst = ctypes.CDLL(ctypes.util.find_library("Xtst"))
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
x11.XStringToKeysym.restype = ctypes.c_ulong
x11.XStringToKeysym.argtypes = [ctypes.c_char_p]
x11.XKeysymToKeycode.restype = ctypes.c_ubyte
x11.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
x11.XFlush.argtypes = [ctypes.c_void_p]
x11.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
xtst.XTestFakeKeyEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
xtst.XTestFakeMotionEvent.argtypes = [
    ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_ulong,
]

display = x11.XOpenDisplay(None)
if not display:
    sys.exit("xfake: no display")
if sys.argv[1] == "hold":
    print("up", flush=True)
    sys.stdin.read()
elif sys.argv[1] == "tap":
    code = x11.XKeysymToKeycode(display, x11.XStringToKeysym(sys.argv[2].encode()))
    if not code:
        sys.exit("xfake: no such key")
    hold = int(sys.argv[3]) / 1000
    for turn in range(int(sys.argv[4]) if len(sys.argv) > 4 else 1):
        if turn:
            time.sleep(hold)
        xtst.XTestFakeKeyEvent(display, code, 1, 0)
        x11.XSync(display, 0)
        time.sleep(hold)
        xtst.XTestFakeKeyEvent(display, code, 0, 0)
        x11.XSync(display, 0)
else:
    xtst.XTestFakeMotionEvent(display, -1, int(sys.argv[2]), int(sys.argv[3]), 0)
x11.XSync(display, 0)
