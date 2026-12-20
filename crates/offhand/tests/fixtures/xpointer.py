"""Prints where the pointer is on the screen, as `X Y`: what the X server holds,
for the display tests to compare with the point offhand said it moved to.
"""
import ctypes
import ctypes.util
import sys

x11 = ctypes.CDLL(ctypes.util.find_library("X11"))
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
x11.XDefaultRootWindow.restype = ctypes.c_ulong
x11.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
x11.XQueryPointer.argtypes = [ctypes.c_void_p, ctypes.c_ulong] + [ctypes.c_void_p] * 7
display = x11.XOpenDisplay(None)
if not display:
    sys.exit("xpointer: no display")
root = ctypes.c_ulong()
child = ctypes.c_ulong()
x, y, wx, wy, mask = (ctypes.c_int() for _ in range(5))
x11.XQueryPointer(
    display, x11.XDefaultRootWindow(display), ctypes.byref(root), ctypes.byref(child),
    ctypes.byref(x), ctypes.byref(y), ctypes.byref(wx), ctypes.byref(wy), ctypes.byref(mask),
)
print(x.value, y.value)
